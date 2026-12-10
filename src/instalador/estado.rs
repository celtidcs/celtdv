//! Estado persistente de cada componente en la carpeta portable: versión
//! instalada, huella del paquete y fecha de la última comprobación.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::errores::{Error, Resultado};
use crate::plataforma::Componente;

/// Extensión del archivo de estado de un componente (TOML).
const EXTENSION_ESTADO: &str = "estado.toml";

/// Extensión del archivo de estado mientras se escribe.
const EXTENSION_ESTADO_TEMPORAL: &str = "estado.toml.nuevo";

/// Estado de un componente.
///
/// Invariante: si `version` es `Some`, los binarios de esa versión se
/// colocaron completos y verificados; se escribe después de sustituirlos.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoComponente {
    /// Etiqueta de la publicación instalada.
    pub version: Option<String>,
    /// Huella sha256 del paquete instalado.
    pub sha256: Option<String>,
    /// Segundos Unix de la última consulta a la API de publicaciones.
    pub ultima_comprobacion: Option<u64>,
    /// Nombre del archivo oficial instalado. Falta en los estados que
    /// escribieron versiones anteriores.
    #[serde(default)]
    pub archivo: Option<String>,
}

/// Etiqueta que FFmpeg-Builds pone a todas sus publicaciones diarias
/// (https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/latest,
/// la misma dirección que usa la configuración por defecto): no dice la
/// versión, que va en el nombre del archivo, tras el nombre del programa y
/// antes de la etiqueta (`ffmpeg-n8.1-latest-linux64-gpl-8.1.tar.xz`).
pub const ETIQUETA_SIN_VERSION: &str = "latest";

/// Separador de los tramos del nombre del archivo de FFmpeg-Builds.
const SEPARADOR_DEL_NOMBRE: char = '-';

impl EstadoComponente {
    /// La versión que se muestra al usuario: la etiqueta o, si la etiqueta
    /// es [`ETIQUETA_SIN_VERSION`], el tramo del nombre del archivo que va
    /// justo antes de ella (`n8.1`). Lógica pura.
    pub fn version_visible(&self) -> Option<String> {
        let etiqueta = self.version.as_deref()?;
        if etiqueta != ETIQUETA_SIN_VERSION {
            return Some(etiqueta.to_string());
        }
        let desde_el_archivo = self.archivo.as_deref().and_then(|archivo| {
            let tramos: Vec<&str> = archivo.split(SEPARADOR_DEL_NOMBRE).collect();
            let posicion = tramos.iter().position(|t| *t == ETIQUETA_SIN_VERSION)?;
            posicion
                .checked_sub(1)
                .filter(|anterior| *anterior > 0)
                .and_then(|anterior| tramos.get(anterior))
                .map(|tramo| (*tramo).to_string())
        });
        Some(desde_el_archivo.unwrap_or_else(|| etiqueta.to_string()))
    }
}

/// Ruta del archivo de estado de `componente` en la carpeta de binarios.
pub fn ruta(carpeta_binarios: &Path, componente: Componente) -> PathBuf {
    carpeta_binarios.join(format!("{}.{EXTENSION_ESTADO}", componente.identificador()))
}

/// Lee el estado. Si el archivo no existe o está dañado, devuelve el estado
/// vacío, lo que obliga a reinstalar: es lo seguro.
pub fn leer(carpeta_binarios: &Path, componente: Componente) -> EstadoComponente {
    fs::read_to_string(ruta(carpeta_binarios, componente))
        .ok()
        .and_then(|texto| toml::from_str(&texto).ok())
        .unwrap_or_default()
}

/// Escribe el estado de forma atómica (archivo temporal y renombrado).
///
/// # Errores
/// [`Error::Disco`].
pub fn escribir(
    carpeta_binarios: &Path,
    componente: Componente,
    estado: &EstadoComponente,
) -> Resultado<()> {
    let destino = ruta(carpeta_binarios, componente);
    let temporal = carpeta_binarios.join(format!(
        "{}.{EXTENSION_ESTADO_TEMPORAL}",
        componente.identificador()
    ));
    let texto = toml::to_string(estado).map_err(|e| Error::Disco {
        ruta: destino.clone(),
        origen: std::io::Error::other(e),
    })?;
    fs::write(&temporal, texto).map_err(|origen| Error::Disco {
        ruta: temporal.clone(),
        origen,
    })?;
    fs::rename(&temporal, &destino).map_err(|origen| Error::Disco {
        ruta: destino,
        origen,
    })
}

#[cfg(test)]
mod pruebas;
