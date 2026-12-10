//! Archivos a medias que deja una descarga detenida.
//!
//! yt-dlp anuncia cada archivo que va a escribir con una línea
//! `[download] Destination: <ruta>` y, mientras descarga, usa `<ruta>.part`,
//! `<ruta>.ytdl` y, en descargas por fragmentos, `<ruta>.part-Frag<n>`.
//! Al detener una descarga se borran solo esos archivos de esa descarga.

use std::fs;
use std::path::{Path, PathBuf};

/// Prefijo de las líneas con las que yt-dlp anuncia un destino.
const PREFIJO_DESTINO: &str = "[download] Destination: ";

/// Extensiones auxiliares que yt-dlp añade al destino mientras descarga.
const EXTENSIONES_PARCIALES: [&str; 2] = [".part", ".ytdl"];

/// Prefijo añadido a los fragmentos de una descarga fragmentada.
const PREFIJO_FRAGMENTO: &str = ".part-Frag";

/// Si la línea anuncia un destino, devuelve su ruta. Lógica pura.
pub fn destino_en_linea(linea: &str) -> Option<PathBuf> {
    let ruta = linea.trim_end().strip_prefix(PREFIJO_DESTINO)?;
    (!ruta.is_empty()).then(|| PathBuf::from(ruta))
}

/// Archivos que pueden quedar de un destino: el propio destino incompleto,
/// sus auxiliares y sus fragmentos. Lógica pura salvo `fragmentos`, que se
/// pasan ya listados.
pub fn archivos_de(destino: &Path, fragmentos: &[PathBuf]) -> Vec<PathBuf> {
    let mut archivos = vec![destino.to_path_buf()];
    for extension in EXTENSIONES_PARCIALES {
        let mut con_extension = destino.as_os_str().to_owned();
        con_extension.push(extension);
        archivos.push(PathBuf::from(con_extension));
    }
    archivos.extend_from_slice(fragmentos);
    archivos
}

/// Lista los fragmentos `<destino>.part-Frag*` que existan.
fn fragmentos_de(destino: &Path) -> Vec<PathBuf> {
    let (Some(carpeta), Some(nombre)) = (destino.parent(), destino.file_name()) else {
        return Vec::new();
    };
    let mut prefijo = nombre.to_os_string();
    prefijo.push(PREFIJO_FRAGMENTO);
    let prefijo = prefijo.to_string_lossy().into_owned();
    fs::read_dir(carpeta)
        .map(|lectura| {
            lectura
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(&prefijo))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Indica si `destino` está dentro de `carpeta`, tras resolver los `..` y
/// los enlaces de los dos. Si alguno no existe, no lo está.
fn dentro_de(destino: &Path, carpeta: &Path) -> bool {
    let (Some(padre), Ok(carpeta)) = (destino.parent(), fs::canonicalize(carpeta)) else {
        return false;
    };
    fs::canonicalize(padre).is_ok_and(|padre| padre.starts_with(carpeta))
}

/// Borra los archivos a medias de los destinos indicados que estén dentro
/// de `carpeta`, la de la descarga. Las rutas vienen de la salida de
/// yt-dlp, con el título que da el sitio: lo que quede fuera de la carpeta
/// no se toca.
///
/// # Devuelve
/// Los archivos borrados. Los que no existen o no se pueden borrar se
/// omiten: es limpieza tras una cancelación y no debe tapar el resultado.
pub fn borrar(destinos: &[PathBuf], carpeta: &Path) -> Vec<PathBuf> {
    destinos
        .iter()
        .filter(|d| dentro_de(d, carpeta))
        .flat_map(|d| archivos_de(d, &fragmentos_de(d)))
        .filter(|archivo| fs::remove_file(archivo).is_ok())
        .collect()
}

#[cfg(test)]
mod pruebas;
