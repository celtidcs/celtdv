//! Historial persistente de descargas en la carpeta portable.
//!
//! Se guarda como JSON con número de versión del formato. La escritura es
//! atómica (archivo temporal y renombrado). Un archivo dañado o de una
//! versión desconocida no impide arrancar: se aparta con otro nombre y se
//! empieza un historial vacío.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::errores::{Error, Resultado};

/// Versión del formato del archivo de historial.
pub const VERSION_FORMATO: u32 = 1;

/// Nombre del archivo de historial dentro de la carpeta de datos.
pub const NOMBRE_ARCHIVO: &str = "historial.json";

/// Sufijo del archivo temporal durante la escritura.
const SUFIJO_TEMPORAL: &str = ".nuevo";

/// Sufijo con el que se aparta un historial dañado.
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
    /// La detuvo el usuario.
    Cancelada,
    /// Falló, con la descripción del error.
    Fallida(String),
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
    /// Descripción del formato pedido.
    pub formato: String,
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

/// Interpreta el texto del archivo de historial.
///
/// # Errores
/// [`Error::HistorialDanado`] si no es el JSON esperado o
/// su versión no es [`VERSION_FORMATO`].
pub fn analizar(texto: &str, ruta: &Path) -> Resultado<Vec<EntradaHistorial>> {
    let archivo: ArchivoHistorial =
        serde_json::from_str(texto).map_err(|e| Error::HistorialDanado {
            ruta: ruta.to_path_buf(),
            detalle: e.to_string(),
        })?;
    if archivo.version != VERSION_FORMATO {
        return Err(Error::HistorialDanado {
            ruta: ruta.to_path_buf(),
            detalle: crate::textos::version_de_historial_desconocida(archivo.version),
        });
    }
    Ok(archivo.entradas)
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
}

impl Historial {
    /// Carga el historial de `carpeta_datos`.
    ///
    /// # Devuelve
    /// El historial y, si el archivo estaba dañado, el error (el archivo se
    /// ha apartado con el sufijo `.danado` y se empieza vacío).
    pub fn cargar(carpeta_datos: &Path) -> (Self, Option<Error>) {
        let ruta = carpeta_datos.join(NOMBRE_ARCHIVO);
        let leido = match fs::read_to_string(&ruta) {
            Ok(texto) => analizar(&texto, &ruta),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(origen) => Err(Error::Disco {
                ruta: ruta.clone(),
                origen,
            }),
        };
        match leido {
            Ok(entradas) => (Self { ruta, entradas }, None),
            Err(error) => {
                let mut apartado = ruta.as_os_str().to_owned();
                apartado.push(SUFIJO_DANADO);
                // Si no se puede apartar, se sobrescribirá al guardar.
                let _ = fs::rename(&ruta, PathBuf::from(apartado));
                (
                    Self {
                        ruta,
                        entradas: Vec::new(),
                    },
                    Some(error),
                )
            }
        }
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
    fn guardar(&self) -> Resultado<()> {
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
