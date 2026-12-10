//! Configuración de CeltDV.
//!
//! La configuración vive en un archivo TOML junto al ejecutable
//! ([`NOMBRE_ARCHIVO_CONFIGURACION`]). Sus valores por defecto se declaran en
//! un único sitio, `src/configuracion_por_defecto.toml`, documentado línea a
//! línea; si el archivo falta, se crea con ese mismo texto.
//!
//! Los valores se validan al leerlos (frontera del sistema): huellas sha256
//! bien formadas, direcciones `https://`, nombres de carpeta simples y
//! tiempos positivos. El resto del programa recibe valores ya válidos.
//!
//! El archivo del usuario se lee con [`analizar_tolerante`]: lo que no se
//! entiende, lo que falta y lo que no es válido toma el valor por defecto,
//! con un aviso, y el programa arranca igual.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::num::NonZeroU64;
use std::path::{Component, Path};

use serde::Deserialize;

use crate::componentes::DESCRIPTORES;
use crate::errores::{Error, MotivoInvalidez, Resultado};
use crate::plataforma::{Componente, Plataforma};

mod fusion;
pub use fusion::{
    analizar_bytes_tolerante, analizar_tolerante, avisos_de_origen, AvisoDeConfiguracion,
    ConfiguracionLeida, TipoDeAviso, SERVIDOR_OFICIAL,
};

/// Nombre del archivo de configuración, junto al ejecutable. No puede estar
/// en la propia configuración porque es lo que permite encontrarla.
pub const NOMBRE_ARCHIVO_CONFIGURACION: &str = "celtdv.toml";

/// Texto de la configuración por defecto, con sus comentarios y las fuentes
/// oficiales de cada huella.
pub const TEXTO_CONFIGURACION_POR_DEFECTO: &str = include_str!("configuracion_por_defecto.toml");

/// Longitud en cifras hexadecimales de una huella sha256 (256 bits / 4 bits
/// por cifra), según FIPS 180-4.
const CIFRAS_HEXADECIMALES_SHA256: usize = 64;

/// Prefijo exigido a las direcciones de descarga de paquetes.
const PREFIJO_HTTPS: &str = "https://";

/// Bytes por megabyte (10^6, como los tamaños que publica GitHub).
pub const BYTES_POR_MEGABYTE: u64 = 1_000_000;

/// Sección de `celtdv.toml` con los orígenes de los componentes.
const SECCION_COMPONENTES: &str = "componentes";

/// Huella sha256 en minúsculas, validada.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct HuellaSha256(String);

impl HuellaSha256 {
    /// Devuelve la huella en hexadecimal y minúsculas.
    pub fn como_texto(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for HuellaSha256 {
    type Error = Error;

    /// Acepta 64 cifras hexadecimales (en mayúsculas o minúsculas) y las
    /// guarda en minúsculas. Cualquier otra cosa es
    /// [`MotivoInvalidez::HuellaMalFormada`].
    fn try_from(valor: String) -> Resultado<Self> {
        let normalizada = valor.trim().to_ascii_lowercase();
        let bien_formada = normalizada.len() == CIFRAS_HEXADECIMALES_SHA256
            && normalizada.chars().all(|c| c.is_ascii_hexdigit());
        if !bien_formada {
            return Err(Error::ValorNoValido {
                campo: "sha256".into(),
                valor,
                motivo: MotivoInvalidez::HuellaMalFormada,
            });
        }
        Ok(Self(normalizada))
    }
}

/// Dirección de descarga que empieza por `https://`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct UrlHttps(String);

impl UrlHttps {
    /// Devuelve la dirección.
    pub fn como_texto(&self) -> &str {
        &self.0
    }

    /// El servidor de la dirección: lo que va tras `https://` hasta la
    /// primera `/`, `:`, `?` o `#`, sin el usuario si lo hubiera.
    #[must_use]
    pub fn servidor(&self) -> &str {
        let resto = self.0.strip_prefix(PREFIJO_HTTPS).unwrap_or(&self.0);
        let autoridad = resto.split(['/', '?', '#']).next().unwrap_or(resto);
        let sin_usuario = autoridad.rsplit('@').next().unwrap_or(autoridad);
        sin_usuario.split(':').next().unwrap_or(sin_usuario)
    }
}

impl TryFrom<String> for UrlHttps {
    type Error = Error;

    /// Rechaza con [`MotivoInvalidez::UrlNoSegura`] lo que no empiece por
    /// `https://` o contenga espacios.
    fn try_from(valor: String) -> Resultado<Self> {
        let valida = valor.starts_with(PREFIJO_HTTPS)
            && valor.len() > PREFIJO_HTTPS.len()
            && !valor.chars().any(|c| c.is_whitespace() || c.is_control());
        if !valida {
            return Err(Error::ValorNoValido {
                campo: "url".into(),
                valor,
                motivo: MotivoInvalidez::UrlNoSegura,
            });
        }
        Ok(Self(valor))
    }
}

/// Final de la página de la última publicación de un repositorio de GitHub
/// (https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases).
/// GitHub la redirige a la página de la etiqueta de esa publicación.
pub const FINAL_PAGINA_ULTIMA: &str = "/releases/latest";

/// Lo que va tras el repositorio en la página de una etiqueta:
/// `<repositorio>/releases/tag/<etiqueta>`.
pub const FINAL_PAGINA_ETIQUETA: &str = "/releases/tag/";

/// Página de la última publicación de un repositorio de GitHub
/// (`https://github.com/<dueño>/<repositorio>/releases/latest`). Se consulta
/// sin seguir la redirección, así que no gasta la cuota de la API de GitHub.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct PaginaUltima(UrlHttps);

impl PaginaUltima {
    /// Devuelve la dirección.
    pub fn como_url(&self) -> &UrlHttps {
        &self.0
    }

    /// Comienzo de la página de cualquier etiqueta del mismo repositorio,
    /// `<repositorio>/releases/tag/`.
    pub fn prefijo_de_etiqueta(&self) -> String {
        let texto = self.0.como_texto();
        let repositorio = texto.strip_suffix(FINAL_PAGINA_ULTIMA).unwrap_or(texto);
        format!("{repositorio}{FINAL_PAGINA_ETIQUETA}")
    }
}

impl TryFrom<String> for PaginaUltima {
    type Error = Error;

    /// Exige una dirección `https://` terminada en [`FINAL_PAGINA_ULTIMA`];
    /// si no, [`MotivoInvalidez::PaginaUltimaNoValida`].
    fn try_from(valor: String) -> Resultado<Self> {
        let url = UrlHttps::try_from(valor)?;
        let repositorio = url.como_texto().strip_suffix(FINAL_PAGINA_ULTIMA);
        if !repositorio.is_some_and(|r| r.len() > PREFIJO_HTTPS.len()) {
            return Err(Error::ValorNoValido {
                campo: "pagina_ultima".into(),
                valor: url.como_texto().to_string(),
                motivo: MotivoInvalidez::PaginaUltimaNoValida,
            });
        }
        Ok(Self(url))
    }
}

/// Nombre de carpeta de un solo componente, sin separadores, `.` ni `..`.
/// Garantiza que las carpetas de datos quedan dentro de la carpeta del
/// ejecutable.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct NombreCarpeta(String);

impl NombreCarpeta {
    /// Devuelve el nombre.
    pub fn como_texto(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for NombreCarpeta {
    type Error = Error;

    /// Rechaza con [`MotivoInvalidez::NombreCarpetaNoSimple`] los nombres
    /// vacíos, con separadores (`/` o `\`), `.`, `..` o rutas absolutas.
    fn try_from(valor: String) -> Resultado<Self> {
        let mut componentes = Path::new(&valor).components();
        let simple = matches!(componentes.next(), Some(Component::Normal(_)))
            && componentes.next().is_none()
            && !valor.contains(['/', '\\']);
        if !simple {
            return Err(Error::ValorNoValido {
                campo: "carpetas".into(),
                valor,
                motivo: MotivoInvalidez::NombreCarpetaNoSimple,
            });
        }
        Ok(Self(valor))
    }
}

/// Parámetros generales.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct General {
    /// Segundos máximos para conectar con el servidor de un paquete.
    pub segundos_espera_conexion: NonZeroU64,
    /// Segundos máximos para descargar un paquete completo.
    pub segundos_espera_total_paquete: NonZeroU64,
    /// Tamaño máximo de un paquete, en megabytes.
    pub megabytes_maximos_por_paquete: NonZeroU64,
    /// Tamaño máximo de cada binario al descomprimir un paquete, en
    /// megabytes.
    pub megabytes_maximos_por_binario: NonZeroU64,
    /// Tamaño a partir del cual el registro de errores se rota, en
    /// megabytes.
    pub megabytes_maximos_del_registro: NonZeroU64,
    /// Segundos máximos de una petición pequeña (redirección, lista de
    /// huellas o firma).
    pub segundos_espera_total_lista: NonZeroU64,
    /// Segundos máximos de una consulta de formatos o de una lista.
    pub segundos_maximos_de_consulta: NonZeroU64,
    /// Carpeta de destino propuesta al abrir; vacía = «Descargas».
    pub carpeta_destino_inicial: String,
}

impl General {
    /// Tamaño máximo de un paquete, en bytes.
    pub fn bytes_maximos_por_paquete(&self) -> u64 {
        self.megabytes_maximos_por_paquete
            .get()
            .saturating_mul(BYTES_POR_MEGABYTE)
    }

    /// Tamaño a partir del cual se rota el registro de errores, en bytes.
    pub fn bytes_maximos_del_registro(&self) -> u64 {
        self.megabytes_maximos_del_registro
            .get()
            .saturating_mul(BYTES_POR_MEGABYTE)
    }

    /// Tamaño máximo de cada binario descomprimido, en bytes.
    pub fn bytes_maximos_por_binario(&self) -> u64 {
        self.megabytes_maximos_por_binario
            .get()
            .saturating_mul(BYTES_POR_MEGABYTE)
    }
}

/// Nombres de las carpetas portables.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NombresCarpetas {
    /// Carpeta de datos, junto al ejecutable.
    pub datos: NombreCarpeta,
    /// Binarios de yt-dlp, ffmpeg y deno, dentro de `datos`.
    pub binarios: NombreCarpeta,
    /// Caché de yt-dlp, dentro de `datos`.
    pub cache_ytdlp: NombreCarpeta,
    /// Caché de deno (`DENO_DIR`), dentro de `datos`.
    pub cache_deno: NombreCarpeta,
    /// Descargas parciales y extracciones, dentro de `datos`.
    pub temporales: NombreCarpeta,
    /// Registro de errores, dentro de `datos`.
    pub registro: NombreCarpeta,
    /// Caché del controlador gráfico (Mesa en Linux), dentro de `datos`.
    pub cache_graficos: NombreCarpeta,
}

/// Comodín de los patrones de archivo: equivale a cualquier texto.
const COMODIN: char = '*';

/// Marcador de [`OrigenComponente::archivo_huellas`] que se sustituye por el
/// nombre del archivo descargado.
pub const MARCADOR_ARCHIVO: &str = "{archivo}";

/// Indica si `texto` es un nombre de archivo simple: no vacío, sin
/// separadores, sin `..` y sin espacios ni caracteres de control. Se aplica a
/// todo nombre que llega de la configuración o de la API de publicaciones.
pub fn es_nombre_simple(texto: &str) -> bool {
    !texto.is_empty()
        && texto != "."
        && !texto.contains("..")
        && !texto.contains(['/', '\\'])
        && !texto.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Patrón de nombre de archivo con, como mucho, un comodín `*`.
///
/// Invariante: es un nombre simple (ver [`es_nombre_simple`]) con cero o un
/// comodín.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct PatronArchivo(String);

impl PatronArchivo {
    /// Indica si `nombre` encaja con el patrón: igual si no hay comodín, o
    /// que empiece por lo anterior al comodín y acabe por lo posterior, sin
    /// solaparse.
    pub fn encaja(&self, nombre: &str) -> bool {
        match self.0.split_once(COMODIN) {
            None => nombre == self.0,
            Some((inicio, fin)) => {
                nombre.len() >= inicio.len() + fin.len()
                    && nombre.starts_with(inicio)
                    && nombre.ends_with(fin)
            }
        }
    }

    /// Devuelve el patrón.
    pub fn como_texto(&self) -> &str {
        &self.0
    }

    /// El nombre exacto si el patrón no tiene comodín.
    pub fn literal(&self) -> Option<&str> {
        (!self.0.contains(COMODIN)).then_some(self.0.as_str())
    }
}

impl TryFrom<String> for PatronArchivo {
    type Error = Error;

    /// Rechaza con [`MotivoInvalidez::PatronNoValido`] los patrones que no
    /// son nombres simples o tienen más de un comodín.
    fn try_from(valor: String) -> Resultado<Self> {
        let valido = es_nombre_simple(&valor) && valor.matches(COMODIN).count() <= 1;
        if !valido {
            return Err(Error::ValorNoValido {
                campo: "archivo_windows/archivo_linux".into(),
                valor,
                motivo: MotivoInvalidez::PatronNoValido,
            });
        }
        Ok(Self(valor))
    }
}

/// Nombre de la lista de huellas de una publicación; puede contener
/// [`MARCADOR_ARCHIVO`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct PlantillaHuellas(String);

impl PlantillaHuellas {
    /// Nombre de la lista de huellas para el archivo `archivo`.
    pub fn para(&self, archivo: &str) -> String {
        self.0.replace(MARCADOR_ARCHIVO, archivo)
    }

    /// Indica si el nombre de la lista depende del archivo.
    pub fn depende_del_archivo(&self) -> bool {
        self.0.contains(MARCADOR_ARCHIVO)
    }
}

impl TryFrom<String> for PlantillaHuellas {
    type Error = Error;

    /// Rechaza con [`MotivoInvalidez::PatronNoValido`] lo que, sin el
    /// marcador, no sea un nombre simple.
    fn try_from(valor: String) -> Resultado<Self> {
        if !es_nombre_simple(&valor.replace(MARCADOR_ARCHIVO, "x")) {
            return Err(Error::ValorNoValido {
                campo: "archivo_huellas".into(),
                valor,
                motivo: MotivoInvalidez::PatronNoValido,
            });
        }
        Ok(Self(valor))
    }
}

/// Formato de la lista oficial de huellas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatoHuellas {
    /// Formato de `sha256sum`: una línea `huella  nombre` por archivo.
    Sha256sum,
    /// La lista contiene una sola huella (en cualquier formato de texto).
    HuellaUnica,
}

/// Origen oficial de un componente y política de actualización.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrigenComponente {
    /// Página de la última publicación: su redirección da la etiqueta.
    pub pagina_ultima: PaginaUltima,
    /// Base de descarga: el archivo está en `base/<etiqueta>/<archivo>`.
    pub base_descargas: UrlHttps,
    /// La etiqueta de la última publicación tiene que empezar por este
    /// prefijo; si no, no se instala.
    pub prefijo_etiqueta: String,
    /// Nombre de la lista oficial de huellas de la publicación.
    pub archivo_huellas: PlantillaHuellas,
    /// Formato de esa lista.
    pub formato_huellas: FormatoHuellas,
    /// Horas mínimas entre dos comprobaciones automáticas.
    pub horas_entre_comprobaciones: NonZeroU64,
    /// Patrón del archivo para Windows x86_64.
    pub archivo_windows: PatronArchivo,
    /// Patrón del archivo para Linux x86_64.
    pub archivo_linux: PatronArchivo,
}

impl OrigenComponente {
    /// Patrón del archivo de la plataforma indicada.
    pub fn patron(&self, plataforma: Plataforma) -> &PatronArchivo {
        match plataforma {
            Plataforma::Windows => &self.archivo_windows,
            Plataforma::Linux => &self.archivo_linux,
        }
    }

    /// Segundos mínimos entre dos comprobaciones automáticas.
    pub fn segundos_entre_comprobaciones(&self) -> u64 {
        self.horas_entre_comprobaciones
            .get()
            .saturating_mul(crate::calendario::SEGUNDOS_POR_HORA)
    }
}

/// Orígenes de los componentes, uno por fila de
/// [`crate::componentes::DESCRIPTORES`]. En `celtdv.toml` es la sección
/// `[componentes]`, con una subsección por clave de configuración.
///
/// Invariante: tiene un origen por componente, en el orden de la tabla.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "BTreeMap<String, OrigenComponente>")]
pub struct Componentes(Vec<OrigenComponente>);

impl Componentes {
    /// Devuelve el origen de un componente.
    pub fn de(&self, componente: Componente) -> &OrigenComponente {
        &self.0[componente as usize]
    }
}

impl TryFrom<BTreeMap<String, OrigenComponente>> for Componentes {
    type Error = Error;

    /// Toma de `origenes` uno por componente de la tabla.
    ///
    /// # Errores
    /// [`Error::ValorNoValido`] si falta alguno o sobra una clave.
    fn try_from(mut origenes: BTreeMap<String, OrigenComponente>) -> Resultado<Self> {
        let incompletos = |valor: String| Error::ValorNoValido {
            campo: SECCION_COMPONENTES.to_string(),
            valor,
            motivo: MotivoInvalidez::ComponentesIncompletos,
        };
        let mut ordenados = Vec::with_capacity(DESCRIPTORES.len());
        let mut faltan = Vec::new();
        for descriptor in &DESCRIPTORES {
            match origenes.remove(descriptor.clave_de_configuracion) {
                Some(origen) => ordenados.push(origen),
                None => faltan.push(descriptor.clave_de_configuracion),
            }
        }
        if let Some(sobra) = origenes.into_keys().next() {
            return Err(incompletos(sobra));
        }
        if !faltan.is_empty() {
            return Err(incompletos(faltan.join(", ")));
        }
        Ok(Self(ordenados))
    }
}

/// Configuración completa y validada.
///
/// Invariante: todos los valores han pasado la validación de sus tipos
/// envoltorio al leerse; no se modifican después.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Configuracion {
    /// Parámetros generales.
    pub general: General,
    /// Nombres de carpetas.
    pub carpetas: NombresCarpetas,
    /// Componentes externos.
    pub componentes: Componentes,
    /// Comprobación de versión nueva de CeltDV (sección
    /// `[aviso_de_version]`); si falta, activada con los ajustes de fábrica.
    #[serde(default)]
    pub aviso_de_version: crate::aviso_de_version::PreferenciasDeVersion,
}

/// Analiza un texto TOML como configuración.
///
/// # Parámetros
/// - `texto`: contenido del archivo.
/// - `ruta`: ruta del archivo, solo para el contexto del error.
///
/// # Errores
/// [`Error::ConfiguracionMalFormada`] si el TOML no es válido, le faltan
/// campos, sobran campos o algún valor no supera su validación.
pub fn analizar(texto: &str, ruta: &Path) -> Resultado<Configuracion> {
    toml::from_str(texto).map_err(|e| Error::ConfiguracionMalFormada {
        ruta: ruta.to_path_buf(),
        detalle: e.to_string(),
    })
}

/// Devuelve la configuración por defecto.
///
/// # Errores
/// Solo si el texto por defecto estuviera mal escrito; una prueba unitaria
/// lo impide.
pub fn por_defecto() -> Resultado<Configuracion> {
    analizar(
        TEXTO_CONFIGURACION_POR_DEFECTO,
        Path::new(NOMBRE_ARCHIVO_CONFIGURACION),
    )
}

/// Lee la configuración de `ruta` con [`analizar_bytes_tolerante`]; si el
/// archivo no existe, lo crea con los valores por defecto y los devuelve.
/// Un archivo que existe no se escribe nunca, tenga lo que tenga.
///
/// # Efectos secundarios
/// Puede crear el archivo `ruta` si no existe.
///
/// # Errores
/// [`Error::LeerConfiguracion`] si el archivo existe y no se puede leer o
/// no es UTF-8, y [`Error::EscribirConfiguracion`] si no se puede crear.
pub fn cargar_o_crear(ruta: &Path) -> Resultado<ConfiguracionLeida> {
    match fs::read(ruta) {
        Ok(bytes) => analizar_bytes_tolerante(&bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::write(ruta, TEXTO_CONFIGURACION_POR_DEFECTO).map_err(|origen| {
                Error::EscribirConfiguracion {
                    ruta: ruta.to_path_buf(),
                    origen,
                }
            })?;
            analizar_tolerante(TEXTO_CONFIGURACION_POR_DEFECTO)
        }
        Err(origen) => Err(Error::LeerConfiguracion {
            ruta: ruta.to_path_buf(),
            origen,
        }),
    }
}

#[cfg(test)]
mod pruebas;
