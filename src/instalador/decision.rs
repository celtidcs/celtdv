//! Decisiones de la actualización automática.
//!
//! Lógica pura: el reloj (segundos Unix) y las versiones llegan como
//! parámetros, de modo que se prueba sin red ni reloj real.

use std::cmp::Ordering;

/// Indica si hay que consultar la API de publicaciones.
///
/// # Parámetros
/// - `instalado`: el componente está instalado y es utilizable.
/// - `ultima_comprobacion`: segundos Unix de la última consulta, si la hubo.
/// - `ahora`: segundos Unix actuales.
/// - `intervalo`: segundos mínimos entre dos consultas automáticas.
/// - `forzar`: el usuario pulsó «Buscar actualizaciones».
///
/// Si no está instalado, siempre hay que consultar. Si el reloj ha ido hacia
/// atrás (última comprobación en el futuro), también, para no quedarse sin
/// comprobar indefinidamente.
pub fn toca_comprobar(
    instalado: bool,
    ultima_comprobacion: Option<u64>,
    ahora: u64,
    intervalo: u64,
    forzar: bool,
) -> bool {
    if forzar || !instalado {
        return true;
    }
    match ultima_comprobacion {
        None => true,
        Some(ultima) if ultima > ahora => true,
        Some(ultima) => ahora - ultima >= intervalo,
    }
}

/// Indica si la versión disponible sustituye a la instalada: solo si no hay
/// ninguna instalada o si la disponible es estrictamente posterior (nunca se
/// vuelve a una versión anterior).
pub fn hay_que_actualizar(instalada: Option<&str>, disponible: &str) -> bool {
    match instalada {
        None => true,
        Some(actual) => comparar_versiones(disponible, actual) == Ordering::Greater,
    }
}

/// Compara dos etiquetas de versión tramo a tramo: las cifras se comparan
/// como números y el resto como texto. Así `v2.9.10` > `v2.9.8` y
/// `autobuild-2026-12-05-12-43` > `autobuild-2026-12-04-12-45`.
pub fn comparar_versiones(a: &str, b: &str) -> Ordering {
    let tramos_a = tramos(a);
    let tramos_b = tramos(b);
    for (x, y) in tramos_a.iter().zip(&tramos_b) {
        let orden = match (x, y) {
            (Tramo::Numero(m), Tramo::Numero(n)) => m.cmp(n),
            (Tramo::Texto(s), Tramo::Texto(t)) => s.cmp(t),
            (Tramo::Numero(_), Tramo::Texto(_)) => Ordering::Greater,
            (Tramo::Texto(_), Tramo::Numero(_)) => Ordering::Less,
        };
        if orden != Ordering::Equal {
            return orden;
        }
    }
    tramos_a.len().cmp(&tramos_b.len())
}

/// Tramo de una etiqueta.
#[derive(Debug, PartialEq, Eq)]
enum Tramo<'a> {
    Numero(u128),
    Texto(&'a str),
}

/// Parte una etiqueta en tramos de cifras y de no cifras.
fn tramos(etiqueta: &str) -> Vec<Tramo<'_>> {
    let mut resultado = Vec::new();
    let mut inicio = 0;
    let bytes = etiqueta.as_bytes();
    while inicio < bytes.len() {
        let es_cifra = bytes[inicio].is_ascii_digit();
        let fin = bytes[inicio..]
            .iter()
            .position(|b| b.is_ascii_digit() != es_cifra)
            .map_or(bytes.len(), |p| inicio + p);
        let trozo = &etiqueta[inicio..fin];
        resultado.push(match trozo.parse::<u128>() {
            Ok(n) if es_cifra => Tramo::Numero(n),
            _ => Tramo::Texto(trozo),
        });
        inicio = fin;
    }
    resultado
}

#[cfg(test)]
mod pruebas;
