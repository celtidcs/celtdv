//! Registro de errores en un archivo de la carpeta portable.
//!
//! Cada fallo se anota en una línea con la fecha y hora UTC en formato ISO
//! 8601, el origen y la cadena causal completa, para poder reproducirlo.
//! Cuando el archivo pasa del tamaño máximo de la configuración, se guarda
//! como `errores.log.1` (sustituyendo al anterior) y se empieza otro.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::calendario::{fecha_civil, SEGUNDOS_POR_MINUTO};
use crate::reloj::segundos_unix_ahora;

/// Nombre del archivo de registro dentro de la carpeta de registro.
const NOMBRE_ARCHIVO_REGISTRO: &str = "errores.log";

/// Nombre del registro anterior, guardado al rotar.
const NOMBRE_ARCHIVO_ANTERIOR: &str = "errores.log.1";

/// Archivo de registro de errores: su carpeta y su tamaño máximo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivoDeRegistro {
    carpeta: PathBuf,
    bytes_maximos: u64,
}

impl ArchivoDeRegistro {
    /// Registro en `carpeta`, que rota al pasar de `bytes_maximos`.
    #[must_use]
    pub fn nuevo(carpeta: &Path, bytes_maximos: u64) -> Self {
        Self {
            carpeta: carpeta.to_path_buf(),
            bytes_maximos,
        }
    }

    /// Ruta del archivo de registro.
    #[must_use]
    pub fn ruta(&self) -> PathBuf {
        ruta_archivo(&self.carpeta)
    }

    /// Anota un error. Si no se puede escribir, el fallo se ignora: el
    /// registro nunca debe impedir que el error llegue al usuario.
    pub fn anotar(&self, origen: &str, error: &dyn std::error::Error) {
        self.escribir(&componer_linea(segundos_unix_ahora(), origen, error));
    }

    /// Anota un aviso informativo (sin cadena causal), como los fallos de
    /// la comprobación de versión nueva, que no son errores para el usuario.
    pub fn anotar_aviso(&self, origen: &str, aviso: &dyn std::fmt::Display) {
        self.escribir(&componer_aviso(segundos_unix_ahora(), origen, aviso));
    }

    /// Añade una línea, rotando antes el archivo si haría falta.
    fn escribir(&self, linea: &str) {
        let ruta = self.ruta();
        let tamano = fs::metadata(&ruta).map_or(0, |m| m.len());
        let bytes_linea = u64::try_from(linea.len()).unwrap_or(u64::MAX);
        if hay_que_rotar(tamano, bytes_linea, self.bytes_maximos) {
            // Si no se puede rotar, se sigue escribiendo en el mismo.
            let _ = fs::rename(&ruta, self.carpeta.join(NOMBRE_ARCHIVO_ANTERIOR));
        }
        let archivo = OpenOptions::new().create(true).append(true).open(&ruta);
        if let Ok(mut archivo) = archivo {
            // Ver la documentación de `anotar`: un fallo aquí no se propaga.
            let _ = writeln!(archivo, "{linea}");
        }
    }
}

/// Indica si hay que rotar un registro de `tamano_actual` bytes antes de
/// añadirle una línea de `bytes_linea`: si no está vacío y pasaría de
/// `bytes_maximos`. Un registro vacío nunca rota, aunque la línea sola sea
/// mayor. Lógica pura.
#[must_use]
pub fn hay_que_rotar(tamano_actual: u64, bytes_linea: u64, bytes_maximos: u64) -> bool {
    tamano_actual > 0 && tamano_actual.saturating_add(bytes_linea) > bytes_maximos
}

/// Fecha y hora UTC en formato ISO 8601 («2026-12-10T02:01:01Z»).
#[must_use]
pub fn fecha_legible(segundos_unix: u64) -> String {
    let fecha = fecha_civil(segundos_unix);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        fecha.anio,
        fecha.mes,
        fecha.dia,
        fecha.hora,
        fecha.minuto,
        segundos_unix % SEGUNDOS_POR_MINUTO
    )
}

/// Compone la línea de registro de un error. Un mensaje de varias líneas,
/// como el fallo de yt-dlp con su detalle técnico debajo, se junta en una
/// sola ([`en_una_linea`]), para que cada línea del registro lleve su
/// fecha.
///
/// Lógica pura: recibe la marca de tiempo inyectada.
pub fn componer_linea(segundos_unix: u64, origen: &str, error: &dyn std::error::Error) -> String {
    let mut linea = componer_aviso(segundos_unix, origen, error);
    let mut causa = error.source();
    while let Some(c) = causa {
        linea.push_str(" <- ");
        linea.push_str(&en_una_linea(&c.to_string()));
        causa = c.source();
    }
    linea
}

/// Compone la línea de registro de un aviso, en una sola línea con su
/// fecha. Lógica pura.
pub fn componer_aviso(segundos_unix: u64, origen: &str, aviso: &dyn std::fmt::Display) -> String {
    format!(
        "{} [{origen}] {}",
        fecha_legible(segundos_unix),
        en_una_linea(&aviso.to_string())
    )
}

/// El texto en una sola línea: cada salto de línea, con los espacios que
/// lo rodean, pasa a ser un espacio. Lógica pura.
#[must_use]
pub fn en_una_linea(texto: &str) -> String {
    texto
        .lines()
        .map(str::trim)
        .filter(|trozo| !trozo.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Ruta del archivo de registro de una carpeta.
pub fn ruta_archivo(carpeta_registro: &Path) -> PathBuf {
    carpeta_registro.join(NOMBRE_ARCHIVO_REGISTRO)
}

#[cfg(test)]
mod pruebas;
