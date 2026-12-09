//! Lectura de las listas oficiales de huellas sha256.
//!
//! Lógica pura: recibe el texto de la lista y devuelve la huella del
//! archivo pedido, sin tocar red ni disco.

use crate::config::{FormatoHuellas, HuellaSha256};

/// Prefijo con el que `sha256sum` marca los archivos leídos en modo binario
/// (manual de GNU coreutils, «sha256sum invocation»).
const MARCA_MODO_BINARIO: char = '*';

/// Busca la huella de `archivo` en el texto de una lista oficial.
///
/// # Parámetros
/// - `texto`: contenido de la lista.
/// - `archivo`: nombre exacto del archivo descargado.
/// - `formato`: formato de la lista.
///
/// # Devuelve
/// La huella, o `None` si no está (o, en [`FormatoHuellas::HuellaUnica`],
/// si no hay exactamente una huella en el texto).
pub fn buscar(texto: &str, archivo: &str, formato: FormatoHuellas) -> Option<HuellaSha256> {
    match formato {
        FormatoHuellas::Sha256sum => buscar_en_sha256sum(texto, archivo),
        FormatoHuellas::HuellaUnica => huella_unica(texto),
    }
}

/// Nombres de archivo de la lista, en orden. En
/// [`FormatoHuellas::HuellaUnica`] la lista no nombra archivos.
pub fn nombres(texto: &str, formato: FormatoHuellas) -> Vec<&str> {
    match formato {
        FormatoHuellas::Sha256sum => texto
            .lines()
            .filter_map(linea_sha256sum)
            .map(|(_, nombre)| nombre)
            .collect(),
        FormatoHuellas::HuellaUnica => Vec::new(),
    }
}

/// Formato `sha256sum`: cada línea es `huella  nombre` (o `huella *nombre`).
fn buscar_en_sha256sum(texto: &str, archivo: &str) -> Option<HuellaSha256> {
    texto.lines().find_map(|linea| {
        let (huella, nombre) = linea_sha256sum(linea)?;
        if nombre != archivo {
            return None;
        }
        HuellaSha256::try_from(huella.to_string()).ok()
    })
}

/// Huella y nombre de una línea `huella  nombre` (o `huella *nombre`).
fn linea_sha256sum(linea: &str) -> Option<(&str, &str)> {
    let mut partes = linea.split_whitespace();
    let huella = partes.next()?;
    let nombre = partes.next()?;
    if partes.next().is_some() {
        return None;
    }
    Some((
        huella,
        nombre.strip_prefix(MARCA_MODO_BINARIO).unwrap_or(nombre),
    ))
}

/// La lista contiene una sola huella entre otras palabras (por ejemplo, la
/// salida de `Get-FileHash` que publica deno para Windows).
fn huella_unica(texto: &str) -> Option<HuellaSha256> {
    let mut huellas = texto
        .split(|c: char| !c.is_ascii_hexdigit())
        .filter_map(|palabra| HuellaSha256::try_from(palabra.to_string()).ok());
    let primera = huellas.next()?;
    huellas.next().is_none().then_some(primera)
}

#[cfg(test)]
mod pruebas;
