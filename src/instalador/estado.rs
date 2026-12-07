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
    // Serializar estas tres opciones simples no puede fallar; si fallara, se
    // escribe un estado vacío, que obliga a reinstalar.
    let texto = toml::to_string(estado).unwrap_or_default();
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
