//! Registro de errores en un archivo de la carpeta portable.
//!
//! Cada fallo se anota en una línea con la fecha (segundos desde la época
//! Unix, UTC), el origen y la cadena causal completa, para poder
//! reproducirlo.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Nombre del archivo de registro dentro de la carpeta de registro.
const NOMBRE_ARCHIVO_REGISTRO: &str = "errores.log";

/// Compone la línea de registro de un error.
///
/// Lógica pura: recibe la marca de tiempo inyectada.
pub fn componer_linea(segundos_unix: u64, origen: &str, error: &dyn std::error::Error) -> String {
    let mut linea = format!("{segundos_unix} [{origen}] {error}");
    let mut causa = error.source();
    while let Some(c) = causa {
        linea.push_str(" <- ");
        linea.push_str(&c.to_string());
        causa = c.source();
    }
    linea
}

/// Ruta del archivo de registro.
pub fn ruta_archivo(carpeta_registro: &Path) -> PathBuf {
    carpeta_registro.join(NOMBRE_ARCHIVO_REGISTRO)
}

/// Anota un error en el registro. Si no se puede escribir, el fallo se
/// ignora: el registro nunca debe impedir que el error llegue al usuario.
pub fn anotar(carpeta_registro: &Path, origen: &str, error: &dyn std::error::Error) {
    escribir(
        carpeta_registro,
        &componer_linea(segundos_ahora(), origen, error),
    );
}

/// Anota un aviso informativo (sin cadena causal), como los fallos de la
/// comprobación de versión nueva, que no son errores para el usuario.
pub fn anotar_aviso(carpeta_registro: &Path, origen: &str, aviso: &dyn std::fmt::Display) {
    escribir(
        carpeta_registro,
        &format!("{} [{origen}] {aviso}", segundos_ahora()),
    );
}

fn segundos_ahora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Añade una línea al archivo de registro.
fn escribir(carpeta_registro: &Path, linea: &str) {
    let archivo = OpenOptions::new()
        .create(true)
        .append(true)
        .open(ruta_archivo(carpeta_registro));
    if let Ok(mut archivo) = archivo {
        // Ver la documentación de la función: un fallo aquí no se propaga.
        let _ = writeln!(archivo, "{linea}");
    }
}

#[cfg(test)]
mod pruebas;
