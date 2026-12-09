//! Servicio de CeltDV: el contrato que usa la interfaz.
//!
//! Reúne la configuración, la plataforma, las carpetas portables, el
//! cerrojo que impide actualizar binarios durante una descarga y el
//! historial. La interfaz no llega a la red, al disco ni a los procesos si
//! no es a través de este servicio.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::argumentos::{self, PeticionDescarga, RutasHerramientas, UrlVideo};
use crate::aviso_de_version::descarga_https::DescargadorHttps;
use crate::config::{self, Configuracion};
use crate::errores::{Error, Resultado};
use crate::formatos::{self, InfoConsulta};
use crate::historial::{EntradaHistorial, Historial};
use crate::instalador::{estado, EventoPreparacion, Instalador, ResultadoComprobacion};
use crate::parciales;
use crate::plataforma::{Componente, Plataforma};
use crate::proceso::{
    self, ControlProceso, LineaSalida, OrdenYtDlp, ProbadorPorProceso, ReceptorLineas,
};
use crate::registro;
use crate::rutas::{self, CarpetasPortables};

/// Archivo, en la carpeta de temporales, donde yt-dlp anota las rutas
/// finales de la descarga en curso (solo hay una a la vez).
const NOMBRE_ARCHIVO_RUTAS_FINALES: &str = "rutas-finales.txt";

/// Origen de las líneas del registro con los avisos de `celtdv.toml`.
const ORIGEN_AVISO_CONFIGURACION: &str = "configuración";

/// Versión instalada de un componente y fecha de su última comprobación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionInstalada {
    /// Componente.
    pub componente: Componente,
    /// Etiqueta de la publicación instalada, si la hay.
    pub version: Option<String>,
    /// Segundos Unix de la última comprobación, si la hubo.
    pub ultima_comprobacion: Option<u64>,
}

/// Contexto portable del programa.
///
/// Invariante: la configuración es válida y todas las carpetas cuelgan de
/// la carpeta del ejecutable.
#[derive(Debug)]
pub struct Contexto {
    configuracion: Configuracion,
    plataforma: Plataforma,
    carpetas: CarpetasPortables,
    /// Lo toma cada descarga mientras usa los binarios; la actualización
    /// solo sustituye binarios si está libre.
    cerrojo: Mutex<()>,
    historial: Mutex<Historial>,
    aviso_historial: Option<Error>,
    avisos_de_configuracion: Vec<config::AvisoDeConfiguracion>,
}

impl Contexto {
    /// Carga el contexto a partir del ejecutable en curso.
    ///
    /// # Efectos secundarios
    /// Crea `celtdv.toml` junto al ejecutable si no existe.
    ///
    /// # Errores
    /// [`Error::RutaEjecutable`] y los de [`Contexto::desde_ejecutable`].
    pub fn cargar() -> Resultado<Self> {
        let ejecutable =
            std::env::current_exe().map_err(|origen| Error::RutaEjecutable { origen })?;
        Self::desde_ejecutable(&ejecutable)
    }

    /// Carga el contexto suponiendo que el ejecutable está en
    /// `ruta_ejecutable` (inyectable para las pruebas).
    ///
    /// # Efectos secundarios
    /// Crea el archivo de configuración junto a esa ruta si no existe y las
    /// carpetas portables que falten.
    ///
    /// # Errores
    /// Ruta sin carpeta, configuración ilegible o inválida, carpeta que no
    /// se puede crear o plataforma no soportada.
    pub fn desde_ejecutable(ruta_ejecutable: &Path) -> Resultado<Self> {
        let plataforma = Plataforma::actual()?;
        let ruta_configuracion = rutas::archivo_configuracion(ruta_ejecutable)?;
        let config::ConfiguracionLeida {
            configuracion,
            avisos: avisos_de_configuracion,
        } = config::cargar_o_crear(&ruta_configuracion)?;
        let carpetas =
            CarpetasPortables::desde_ejecutable(ruta_ejecutable, &configuracion.carpetas)?;
        crate::instalador::crear_carpetas(&carpetas)?;
        let (historial, aviso_historial) = Historial::cargar(carpetas.datos());
        if let Some(error) = &aviso_historial {
            registro::anotar(carpetas.registro(), "historial", error);
        }
        for aviso in &avisos_de_configuracion {
            registro::anotar_aviso(carpetas.registro(), ORIGEN_AVISO_CONFIGURACION, aviso);
        }
        Ok(Self {
            configuracion,
            plataforma,
            carpetas,
            cerrojo: Mutex::new(()),
            historial: Mutex::new(historial),
            aviso_historial,
            avisos_de_configuracion,
        })
    }

    /// Carpetas portables.
    pub fn carpetas(&self) -> &CarpetasPortables {
        &self.carpetas
    }

    /// Plataforma en uso.
    pub fn plataforma(&self) -> Plataforma {
        self.plataforma
    }

    /// Configuración en uso.
    pub fn configuracion(&self) -> &Configuracion {
        &self.configuracion
    }

    /// Error al cargar el historial (estaba dañado y se apartó), si lo hubo.
    pub fn aviso_historial(&self) -> Option<&Error> {
        self.aviso_historial.as_ref()
    }

    /// Lo que se corrigió al leer `celtdv.toml`: claves ignoradas, que
    /// faltan o con valores no válidos. Vacío si el archivo estaba bien.
    pub fn avisos_de_configuracion(&self) -> &[config::AvisoDeConfiguracion] {
        &self.avisos_de_configuracion
    }

    /// Carpeta de destino que se propone al abrir: la configurada o, si está
    /// vacía, la carpeta «Descargas» del usuario (o la del ejecutable si el
    /// sistema no la define). Solo se propone; el programa no guarda allí
    /// nada suyo.
    pub fn carpeta_destino_inicial(&self) -> PathBuf {
        let configurada = self.configuracion.general.carpeta_destino_inicial.trim();
        if !configurada.is_empty() {
            return PathBuf::from(configurada);
        }
        dirs::download_dir().unwrap_or_else(|| self.carpetas.base().to_path_buf())
    }

    /// Indica si falta algún componente por instalar.
    pub fn faltan_componentes(&self) -> bool {
        let fuente = FuenteSinRed;
        let instalador = self.instalador(&fuente, &ProbadorPorProceso);
        Componente::TODOS
            .iter()
            .any(|c| !instalador.esta_instalado(*c))
    }

    /// Versiones instaladas y fechas de la última comprobación.
    pub fn versiones(&self) -> Vec<VersionInstalada> {
        Componente::TODOS
            .iter()
            .map(|c| {
                let leido = estado::leer(self.carpetas.binarios(), *c);
                VersionInstalada {
                    componente: *c,
                    version: leido.version_visible(),
                    ultima_comprobacion: leido.ultima_comprobacion,
                }
            })
            .collect()
    }

    /// Instala lo que falte y actualiza lo que toque (o todo si `forzar`).
    ///
    /// # Errores
    /// Solo si un componente que faltaba no se pudo instalar; queda también
    /// en el registro. Los fallos al actualizar componentes ya instalados se
    /// devuelven como [`ResultadoComprobacion::Fallida`] y se anotan.
    pub fn comprobar_actualizaciones(
        &self,
        forzar: bool,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<Vec<(Componente, ResultadoComprobacion)>> {
        let fuente = DescargadorHttps::nuevo(&self.configuracion.general);
        let resultado = self
            .instalador(&fuente, &ProbadorPorProceso)
            .comprobar_todos(segundos_unix_ahora(), forzar, aviso);
        match &resultado {
            Ok(resultados) => {
                for (componente, r) in resultados {
                    if let ResultadoComprobacion::Fallida(error) = r {
                        registro::anotar(
                            self.carpetas.registro(),
                            componente.identificador(),
                            error,
                        );
                    }
                }
            }
            Err(error) => registro::anotar(self.carpetas.registro(), "preparación", error),
        }
        resultado
    }

    fn instalador<'a>(
        &'a self,
        fuente: &'a dyn crate::instalador::descarga::FuenteDePaquetes,
        probador: &'a dyn crate::instalador::ProbadorBinarios,
    ) -> Instalador<'a> {
        Instalador::nuevo(
            fuente,
            probador,
            &crate::instalador::firma::FirmasOficiales,
            &self.configuracion,
            self.plataforma,
            &self.carpetas,
            &self.cerrojo,
        )
    }

    /// Rutas absolutas de las herramientas portables.
    pub fn rutas_herramientas(&self) -> RutasHerramientas {
        RutasHerramientas {
            carpeta_ffmpeg: self.carpetas.binarios().to_path_buf(),
            deno: self.carpetas.binario(self.plataforma, Componente::Deno),
            cache_ytdlp: self.carpetas.cache_ytdlp().to_path_buf(),
            archivo_rutas_finales: self
                .carpetas
                .temporales()
                .join(NOMBRE_ARCHIVO_RUTAS_FINALES),
        }
    }

    fn orden(&self, argumentos: Vec<std::ffi::OsString>) -> OrdenYtDlp {
        OrdenYtDlp {
            programa: self.carpetas.binario(self.plataforma, Componente::YtDlp),
            argumentos,
            cache_deno: self.carpetas.cache_deno().to_path_buf(),
        }
    }

    /// Orden completa de yt-dlp para una petición.
    pub fn orden_para(&self, peticion: &PeticionDescarga) -> OrdenYtDlp {
        self.orden(argumentos::construir(peticion, &self.rutas_herramientas()))
    }

    /// Consulta qué hay detrás de una URL: un vídeo con sus resoluciones
    /// reales o una lista con sus vídeos.
    ///
    /// # Errores
    /// Los del proceso o del análisis del JSON; también quedan en el
    /// registro.
    pub fn consultar(&self, url: &UrlVideo) -> Resultado<InfoConsulta> {
        let resultado = {
            let _permiso = self.tomar_cerrojo();
            proceso::consultar(&self.orden(argumentos::construir_consulta(
                url,
                &self.rutas_herramientas(),
            )))
        }
        .and_then(|texto| formatos::analizar(&texto));
        if let Err(error) = &resultado {
            registro::anotar(self.carpetas.registro(), "consulta", error);
        }
        resultado
    }

    /// Descarga un vídeo con yt-dlp y entrega su salida línea a línea.
    ///
    /// Mientras dura, ninguna actualización sustituye los binarios. Si se
    /// detiene con `control`, borra los archivos a medias de esta descarga.
    ///
    /// # Devuelve
    /// Las rutas finales de los archivos descargados.
    ///
    /// # Errores
    /// Los de [`proceso::ejecutar`] ([`Error::Cancelada`] si se detuvo);
    /// los que no son cancelación quedan también en el registro.
    pub fn descargar(
        &self,
        peticion: &PeticionDescarga,
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<Vec<PathBuf>> {
        self.descargar_con_opciones(peticion, &[], receptor, control)
    }

    /// Como [`Contexto::descargar`], con opciones de yt-dlp añadidas antes
    /// de la URL (ver [`argumentos::construir_con_opciones`]). Las usan las
    /// pruebas de integración; el programa no añade ninguna.
    ///
    /// # Errores
    /// Los de [`Contexto::descargar`].
    pub fn descargar_con_opciones(
        &self,
        peticion: &PeticionDescarga,
        opciones_extra: &[OsString],
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<Vec<PathBuf>> {
        let _permiso = self.tomar_cerrojo();
        let herramientas = self.rutas_herramientas();
        // Un archivo de rutas de una descarga anterior interrumpida no debe
        // mezclarse con esta; si no existe, no hay nada que borrar.
        let _ = fs::remove_file(&herramientas.archivo_rutas_finales);
        let destinos: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let receptor_con_destinos = receptor_de_la_descarga(
            receptor,
            herramientas.archivo_rutas_finales.clone(),
            Arc::clone(&destinos),
        );
        let resultado = proceso::ejecutar(
            &self.orden(argumentos::construir_con_opciones(
                peticion,
                &herramientas,
                opciones_extra,
            )),
            receptor_con_destinos,
            control,
        );
        let finales = leer_rutas_finales(&herramientas.archivo_rutas_finales);
        let _ = fs::remove_file(&herramientas.archivo_rutas_finales);
        match resultado {
            Ok(()) => Ok(finales),
            Err(Error::Cancelada) => {
                parciales::borrar(&bloquear(&destinos));
                Err(Error::Cancelada)
            }
            Err(error) => {
                registro::anotar(self.carpetas.registro(), "descarga", &error);
                Err(error)
            }
        }
    }

    /// Copia de las entradas del historial, de la más antigua a la más
    /// reciente.
    pub fn historial(&self) -> Vec<EntradaHistorial> {
        bloquear(&self.historial).entradas().to_vec()
    }

    /// Añade una entrada al historial y lo guarda.
    ///
    /// # Errores
    /// [`Error::Disco`]; también queda en el registro.
    pub fn anotar_historial(&self, entrada: EntradaHistorial) -> Resultado<()> {
        let resultado = bloquear(&self.historial).anotar(entrada);
        self.anotar_si_falla("historial", &resultado);
        resultado
    }

    /// Vacía el historial.
    ///
    /// # Errores
    /// [`Error::Disco`]; también queda en el registro.
    pub fn borrar_historial(&self) -> Resultado<()> {
        let resultado = bloquear(&self.historial).borrar();
        self.anotar_si_falla("historial", &resultado);
        resultado
    }

    /// Abre una carpeta en el explorador del sistema.
    ///
    /// # Errores
    /// [`Error::LanzarProceso`]; también queda en el registro.
    pub fn abrir_carpeta(&self, carpeta: &Path) -> Resultado<()> {
        let resultado = proceso::abrir_carpeta(carpeta);
        self.anotar_si_falla("abrir carpeta", &resultado);
        resultado
    }

    fn tomar_cerrojo(&self) -> MutexGuard<'_, ()> {
        bloquear(&self.cerrojo)
    }

    fn anotar_si_falla(&self, origen: &str, resultado: &Resultado<()>) {
        if let Err(error) = resultado {
            registro::anotar(self.carpetas.registro(), origen, error);
        }
    }
}

/// Toma un mutex aunque esté envenenado: los datos protegidos (cerrojo
/// vacío, listas e historial) siguen siendo coherentes tras un pánico,
/// porque cada operación sobre ellos es completa o no se hace.
fn bloquear<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Receptor de las líneas de una descarga: anota en `destinos` los
/// archivos que yt-dlp va a escribir (para borrarlos si se detiene) y pasa
/// a `receptor` todas las líneas menos el aviso interno de que escribe en
/// `archivo_rutas_finales`.
fn receptor_de_la_descarga(
    receptor: ReceptorLineas,
    archivo_rutas_finales: PathBuf,
    destinos: Arc<Mutex<Vec<PathBuf>>>,
) -> ReceptorLineas {
    Arc::new(move |linea: LineaSalida| {
        let (LineaSalida::Normal(texto) | LineaSalida::Aviso(texto)) = &linea;
        if argumentos::es_linea_interna(texto, &archivo_rutas_finales) {
            return;
        }
        if let LineaSalida::Normal(texto) = &linea {
            if let Some(destino) = parciales::destino_en_linea(texto) {
                bloquear(&destinos).push(destino);
            }
        }
        receptor(linea);
    })
}

/// Rutas anotadas por `--print-to-file`, una por línea.
fn leer_rutas_finales(archivo: &Path) -> Vec<PathBuf> {
    fs::read_to_string(archivo)
        .map(|texto| {
            texto
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Segundos Unix actuales. Un reloj anterior a 1970 cuenta como 0, lo que
/// solo hace que se compruebe antes de tiempo.
pub fn segundos_unix_ahora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Fuente que nunca descarga, para las consultas que no necesitan red.
struct FuenteSinRed;

impl crate::instalador::descarga::FuenteDePaquetes for FuenteSinRed {
    fn descargar(
        &self,
        url: &config::UrlHttps,
        _destino: &mut dyn std::io::Write,
        _progreso: crate::instalador::descarga::AvisoProgreso<'_>,
    ) -> Resultado<u64> {
        Err(Error::Red {
            url: url.como_texto().to_string(),
            detalle: String::new(),
        })
    }

    fn redireccion(&self, url: &config::UrlHttps) -> Resultado<Option<String>> {
        Err(Error::Red {
            url: url.como_texto().to_string(),
            detalle: String::new(),
        })
    }
}

#[cfg(test)]
mod pruebas;
