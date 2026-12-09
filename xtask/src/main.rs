//! Tareas del proyecto CeltDV, escritas en Rust (`cargo xtask <tarea>`):
//!
//! - `icono`: regenera `recursos/celtdv.ico` a partir de su fuente,
//!   `src/icono.rs`.
//! - `empaquetar`: compila CeltDV en modo publicación y crea el paquete
//!   portable de la plataforma actual (zip en Windows, tar.gz en Linux) con
//!   el ejecutable, la configuración por defecto, yt-dlp, ffmpeg y deno ya
//!   descargados y verificados con sus huellas oficiales, y sus licencias.
//! - `probar-paquete <archivo>`: extrae un paquete en una carpeta nueva y
//!   comprueba que está completo, que sus componentes ejecutan y que CeltDV
//!   arranca (en modo de inspección, sin ventana).

mod empaquetar;
mod enlaces;
mod escritorio;
mod licencias;
mod probar;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Resultado de una tarea: el error es un texto para la consola.
pub type Resultado<T> = Result<T, String>;

/// Uso de las tareas.
const USO: &str = "uso: cargo xtask <icono | empaquetar | probar-paquete <archivo>>";

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let resultado = match argumentos.first().map(String::as_str) {
        Some("icono") => icono(),
        Some("empaquetar") => empaquetar::ejecutar(&raiz()),
        Some("probar-paquete") => match argumentos.get(1) {
            Some(archivo) => probar::ejecutar(&raiz(), Path::new(archivo)),
            None => Err(USO.to_string()),
        },
        _ => Err(USO.to_string()),
    };
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Raíz del espacio de trabajo (la carpeta del programa).
pub fn raiz() -> PathBuf {
    let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
    xtask.parent().unwrap_or(xtask).to_path_buf()
}

/// Carpeta de compilación: `CARGO_TARGET_DIR` o `target/` en la raíz.
pub fn carpeta_target(raiz: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| raiz.join("target"))
}

fn icono() -> Resultado<()> {
    let ruta = raiz().join("recursos").join("celtdv.ico");
    std::fs::write(&ruta, celtdv::icono::ico())
        .map_err(|e| format!("no se pudo escribir {}: {e}", ruta.display()))?;
    println!("icono regenerado: {}", ruta.display());
    Ok(())
}
