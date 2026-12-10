//! Versión completa de ffmpeg a partir de lo que escribe `ffmpeg -version`.
//!
//! FFmpeg-Builds publica ffmpeg con la etiqueta `latest` y la rama en el
//! nombre del archivo (`n8.1`); la versión exacta solo la dice el propio
//! binario. La primera línea de `ffmpeg -version` es
//! «ffmpeg version <versión> Copyright …» (función `print_program_info` de
//! <https://github.com/FFmpeg/FFmpeg/blob/master/fftools/opt_common.c>), y en
//! esas compilaciones la versión es la de `git describe`:
//! `<etiqueta>-<commits>-g<hash>-<fecha>`, por ejemplo
//! `n8.1.4-6-gb017be31ff-20261209`. Se muestra la etiqueta, `n8.1.4`.
//!
//! Lógica pura.

/// Comienzo de la primera línea de `ffmpeg -version`.
const COMIENZO: &str = "ffmpeg version ";

/// Separador de los tramos de `git describe`.
const SEPARADOR: char = '-';

/// Letra que precede al hash abreviado en `git describe`.
const PREFIJO_DEL_HASH: char = 'g';

/// Versión de ffmpeg que dice la salida de `ffmpeg -version`, sin los
/// tramos de `git describe` que siguen a la etiqueta. `None` si la salida
/// no empieza como la de ffmpeg.
#[must_use]
pub fn version_de_ffmpeg(salida: &str) -> Option<String> {
    let version = salida
        .lines()
        .next()?
        .trim_start()
        .strip_prefix(COMIENZO)?
        .split_whitespace()
        .next()?;
    let tramos: Vec<&str> = version.split(SEPARADOR).collect();
    let fin_de_la_etiqueta = (1..tramos.len())
        .find(|&i| es_numero(tramos[i]) && tramos.get(i + 1).is_some_and(|t| es_hash(t)));
    Some(match fin_de_la_etiqueta {
        Some(i) => tramos[..i].join(&SEPARADOR.to_string()),
        None => version.to_string(),
    })
}

/// Tramo de solo cifras: el número de commits de `git describe`.
fn es_numero(tramo: &str) -> bool {
    !tramo.is_empty() && tramo.chars().all(|c| c.is_ascii_digit())
}

/// Tramo `g<hash>` de `git describe`.
fn es_hash(tramo: &str) -> bool {
    tramo
        .strip_prefix(PREFIJO_DEL_HASH)
        .is_some_and(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()))
}

#[cfg(test)]
mod pruebas;
