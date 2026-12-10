//! Lo que deja una descarga de yt-dlp: sus archivos finales y si ya
//! existían antes de empezar.
//!
//! Cuando el archivo final ya está en la carpeta de destino, yt-dlp no lo
//! vuelve a descargar y lo anuncia con la línea
//! `[download] <ruta> has already been downloaded` (o, si la ruta no se
//! puede escribir en la consola, `[download] The file has already been
//! downloaded`), en la función `report_file_already_downloaded` de
//! <https://github.com/yt-dlp/yt-dlp/blob/2026.12.06/yt_dlp/YoutubeDL.py>.
//!
//! yt-dlp solo mira el nombre: un archivo con el mismo título que salió de
//! otro sitio también le parece «ya descargado». [`es_de_otra_fuente`]
//! decide con el historial si de verdad es la misma fuente.
//!
//! Lógica pura.

use std::path::PathBuf;

use crate::historial::EntradaHistorial;
use crate::rutas::sin_prefijo_extendido;

/// Prefijo de la línea con que yt-dlp anuncia que el archivo ya existía.
const PREFIJO_YA_DESCARGADO: &str = "[download] ";

/// Final de esa misma línea.
const FINAL_YA_DESCARGADO: &str = " has already been downloaded";

/// Resultado de una descarga terminada sin error.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Descargado {
    /// Rutas finales que anotó yt-dlp.
    pub archivos: Vec<PathBuf>,
    /// yt-dlp encontró el archivo final ya hecho y no descargó nada.
    pub ya_existia: bool,
}

/// Indica si `linea` es el aviso de yt-dlp de que el archivo ya estaba
/// descargado.
#[must_use]
pub fn anuncia_ya_descargado(linea: &str) -> bool {
    linea
        .trim_end()
        .strip_prefix(PREFIJO_YA_DESCARGADO)
        .is_some_and(|resto| resto.ends_with(FINAL_YA_DESCARGADO))
}

/// Si los `archivos` que yt-dlp dio por ya descargados pueden ser de otra
/// fuente: no todos aparecen en el historial en una entrada de la misma
/// `url`. Sin archivos no hay nada que comparar y se respeta lo que dijo
/// yt-dlp. Un archivo que el historial no conoce (por ejemplo, tras
/// borrarlo) cuenta como de otra fuente: es mejor descargarlo con otro
/// nombre que dar por hecho lo que no se sabe. Las rutas se comparan sin
/// el prefijo extendido de Windows, que el historial no guarda.
#[must_use]
pub fn es_de_otra_fuente(archivos: &[PathBuf], url: &str, historial: &[EntradaHistorial]) -> bool {
    archivos.iter().any(|archivo| {
        let archivo = sin_prefijo_extendido(archivo);
        !historial.iter().any(|entrada| {
            entrada.url == url
                && entrada
                    .archivos
                    .iter()
                    .any(|anotado| sin_prefijo_extendido(anotado) == archivo)
        })
    })
}

#[cfg(test)]
mod pruebas;
