//! Historial persistente de descargas en la carpeta portable.
//!
//! Se guarda como JSON con número de versión del formato. La versión 2
//! guarda el formato pedido tipado; la 1 lo guardaba ya descrito en texto y
//! se sigue leyendo, con ese texto. La escritura es
//! atómica (archivo temporal y renombrado). Un archivo dañado o de una
//! versión desconocida no impide arrancar: se aparta con otro nombre y se
//! empieza un historial vacío.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::argumentos::Formato;
use crate::errores::{Error, Resultado};

/// Versión del formato del archivo de historial.
pub const VERSION_FORMATO: u32 = 2;

/// Versión anterior del formato, que se sigue leyendo.
pub const VERSION_FORMATO_1: u32 = 1;

/// Nombre del archivo de historial dentro de la carpeta de datos.
pub const NOMBRE_ARCHIVO: &str = "historial.json";

/// Sufijo del archivo temporal durante la escritura.
const SUFIJO_TEMPORAL: &str = ".nuevo";

/// Sufijo con el que se aparta un historial dañado; le siguen un guion y
/// los segundos Unix, para no pisar uno apartado antes.
const SUFIJO_DANADO: &str = ".danado";

/// Entradas máximas que se conservan; las más antiguas se descartan. Mil
/// descargas bastan para consultar lo reciente sin que el archivo crezca
/// sin límite.
const ENTRADAS_MAXIMAS: usize = 1000;

/// Cómo terminó una descarga.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultadoDescarga {
    /// Terminó bien.
    Completada,
    /// El archivo ya estaba en la carpeta de destino y yt-dlp no lo volvió
    /// a descargar.
    YaDescargada,
    /// La detuvo el usuario.
    Cancelada,
    /// Falló, con la descripción del error.
    Fallida { mensaje: String },
}

/// El formato de una descarga anotada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatoAnotado {
    /// El formato pedido (versión 2 del archivo).
    Pedido(Formato),
    /// El texto que guardaba una entrada de la versión 1, que no guardaba
    /// el formato tipado.
    DescritoEnVersion1(String),
}

/// Una descarga del historial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntradaHistorial {
    /// Segundos Unix del final de la descarga.
    pub fecha: u64,
    /// Título del vídeo (o la URL si no se conoce).
    pub titulo: String,
    /// URL descargada.
    pub url: String,
    /// Formato pedido.
    pub formato: FormatoAnotado,
    /// Carpeta de destino.
    pub carpeta: PathBuf,
    /// Archivos finales que anotó yt-dlp.
    pub archivos: Vec<PathBuf>,
    /// Resultado.
    pub resultado: ResultadoDescarga,
}

#[derive(Serialize, Deserialize)]
struct ArchivoHistorial {
    version: u32,
    entradas: Vec<EntradaHistorial>,
}

/// Solo la versión del archivo, para saber cómo leer el resto.
#[derive(Deserialize)]
struct SoloVersion {
    version: u32,
}

/// Archivo de la versión 1.
#[derive(Deserialize)]
struct ArchivoVersion1 {
    entradas: Vec<EntradaVersion1>,
}

/// Entrada de la versión 1: el formato en texto y el fallo sin campo.
#[derive(Deserialize)]
struct EntradaVersion1 {
    fecha: u64,
    titulo: String,
    url: String,
    formato: String,
    carpeta: PathBuf,
    archivos: Vec<PathBuf>,
    resultado: ResultadoVersion1,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ResultadoVersion1 {
    Completada,
    YaDescargada,
    Cancelada,
    Fallida(String),
}

impl From<EntradaVersion1> for EntradaHistorial {
    fn from(v1: EntradaVersion1) -> Self {
        let resultado = match v1.resultado {
            ResultadoVersion1::Completada => ResultadoDescarga::Completada,
            ResultadoVersion1::YaDescargada => ResultadoDescarga::YaDescargada,
            ResultadoVersion1::Cancelada => ResultadoDescarga::Cancelada,
            ResultadoVersion1::Fallida(mensaje) => ResultadoDescarga::Fallida { mensaje },
        };
        Self {
            fecha: v1.fecha,
            titulo: v1.titulo,
            url: v1.url,
            formato: FormatoAnotado::DescritoEnVersion1(v1.formato),
            carpeta: v1.carpeta,
            archivos: v1.archivos,
            resultado,
        }
    }
}

/// Lee `texto` como JSON de tipo `T`.
fn leer_json<T: serde::de::DeserializeOwned>(texto: &str, ruta: &Path) -> Resultado<T> {
    serde_json::from_str(texto).map_err(|e| Error::HistorialDanado {
        ruta: ruta.to_path_buf(),
        detalle: e.to_string(),
    })
}

/// Interpreta el texto del archivo de historial.
///
/// # Errores
/// [`Error::HistorialDanado`] si no es el JSON esperado y
/// [`Error::HistorialVersionDesconocida`] si su versión no es
/// [`VERSION_FORMATO`] ni [`VERSION_FORMATO_1`].
pub fn analizar(texto: &str, ruta: &Path) -> Resultado<Vec<EntradaHistorial>> {
    match leer_json::<SoloVersion>(texto, ruta)?.version {
        VERSION_FORMATO => Ok(leer_json::<ArchivoHistorial>(texto, ruta)?.entradas),
        VERSION_FORMATO_1 => Ok(leer_json::<ArchivoVersion1>(texto, ruta)?
            .entradas
            .into_iter()
            .map(EntradaHistorial::from)
            .collect()),
        version => Err(Error::HistorialVersionDesconocida {
            ruta: ruta.to_path_buf(),
            version,
        }),
    }
}

/// Compone el texto del archivo de historial.
///
/// # Errores
/// [`Error::HistorialDanado`] si alguna ruta no se puede representar en
/// JSON (no es UTF-8).
pub fn serializar(entradas: &[EntradaHistorial], ruta: &Path) -> Resultado<String> {
    let archivo = ArchivoHistorial {
        version: VERSION_FORMATO,
        entradas: entradas.to_vec(),
    };
    serde_json::to_string_pretty(&archivo).map_err(|e| Error::HistorialDanado {
        ruta: ruta.to_path_buf(),
        detalle: e.to_string(),
    })
}

/// Historial cargado en memoria y su archivo.
///
/// Invariante: `entradas` coincide con lo último que se guardó con éxito
/// más, si falló el guardado, lo añadido después.
#[derive(Debug)]
pub struct Historial {
    ruta: PathBuf,
    entradas: Vec<EntradaHistorial>,
    /// El archivo existe pero no se pudo leer: no se escribe, para no
    /// perder lo que tenga.
    sin_leer: bool,
}

/// Ruta con la que se aparta el historial dañado `ruta` en el instante
/// `ahora`.
fn ruta_apartada(ruta: &Path, ahora: u64) -> PathBuf {
    let mut apartado = ruta.as_os_str().to_owned();
    apartado.push(format!("{SUFIJO_DANADO}-{ahora}"));
    PathBuf::from(apartado)
}

impl Historial {
    /// Carga el historial de `carpeta_datos`.
    ///
    /// # Devuelve
    /// El historial y, si no se pudo usar el archivo, el error. Si estaba
    /// dañado o era de una versión desconocida, se ha apartado con el
    /// sufijo `.danado-<ahora>` y se empieza vacío. Si no se pudo leer, se
    /// empieza vacío y no se escribe en toda la sesión.
    pub fn cargar(carpeta_datos: &Path, ahora: u64) -> (Self, Option<Error>) {
        let ruta = carpeta_datos.join(NOMBRE_ARCHIVO);
        let leido = match fs::read_to_string(&ruta) {
            Ok(texto) => analizar(&texto, &ruta),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(origen) => Err(Error::Disco {
                ruta: ruta.clone(),
                origen,
            }),
        };
        let (entradas, sin_leer, aviso) = match leido {
            Ok(entradas) => (entradas, false, None),
            Err(
                error @ (Error::HistorialDanado { .. } | Error::HistorialVersionDesconocida { .. }),
            ) => {
                // Si no se puede apartar, se sobrescribirá al guardar.
                let _ = fs::rename(&ruta, ruta_apartada(&ruta, ahora));
                (Vec::new(), false, Some(error))
            }
            Err(error) => (Vec::new(), true, Some(error)),
        };
        (
            Self {
                ruta,
                entradas,
                sin_leer,
            },
            aviso,
        )
    }

    /// Entradas, de la más antigua a la más reciente.
    pub fn entradas(&self) -> &[EntradaHistorial] {
        &self.entradas
    }

    /// Añade una entrada y guarda.
    ///
    /// # Errores
    /// Los de [`Historial::guardar`]; la entrada queda en memoria.
    pub fn anotar(&mut self, entrada: EntradaHistorial) -> Resultado<()> {
        self.entradas.push(entrada);
        let sobrantes = self.entradas.len().saturating_sub(ENTRADAS_MAXIMAS);
        self.entradas.drain(..sobrantes);
        self.guardar()
    }

    /// Vacía el historial y guarda.
    ///
    /// # Errores
    /// Los de [`Historial::guardar`].
    pub fn borrar(&mut self) -> Resultado<()> {
        self.entradas.clear();
        self.guardar()
    }

    /// Escribe el archivo de forma atómica.
    ///
    /// # Errores
    /// [`Error::HistorialSinLeer`] si no se pudo leer al arrancar, y
    /// [`Error::Disco`].
    fn guardar(&self) -> Resultado<()> {
        if self.sin_leer {
            return Err(Error::HistorialSinLeer {
                ruta: self.ruta.clone(),
            });
        }
        let texto = serializar(&self.entradas, &self.ruta)?;
        let mut temporal = self.ruta.as_os_str().to_owned();
        temporal.push(SUFIJO_TEMPORAL);
        let temporal = PathBuf::from(temporal);
        fs::write(&temporal, texto).map_err(|origen| Error::Disco {
            ruta: temporal.clone(),
            origen,
        })?;
        fs::rename(&temporal, &self.ruta).map_err(|origen| Error::Disco {
            ruta: self.ruta.clone(),
            origen,
        })
    }
}

#[cfg(test)]
mod pruebas;
