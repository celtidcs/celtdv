//! Decisiones de la actualización automática.
//!
//! Lógica pura: el reloj (segundos Unix) y las versiones llegan como
//! parámetros, de modo que se prueba sin red ni reloj real.

use std::cmp::Ordering;

use super::estado::EstadoComponente;

/// Cómo se pide una comprobación de componentes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoDeComprobacion {
    /// La del arranque: respeta el intervalo entre comprobaciones.
    Automatica,
    /// El usuario pulsó «Buscar actualizaciones»: ignora el intervalo.
    Forzada,
}

/// Indica si hay que consultar la API de publicaciones.
///
/// # Parámetros
/// - `instalado`: el componente está instalado y es utilizable.
/// - `ultima_comprobacion`: segundos Unix de la última consulta, si la hubo.
/// - `ahora`: segundos Unix actuales.
/// - `intervalo`: segundos mínimos entre dos consultas automáticas.
/// - `modo`: [`ModoDeComprobacion::Forzada`] ignora el intervalo.
///
/// Si no está instalado, siempre hay que consultar. Si el reloj ha ido hacia
/// atrás (última comprobación en el futuro), también, para no quedarse sin
/// comprobar indefinidamente.
pub fn toca_comprobar(
    instalado: bool,
    ultima_comprobacion: Option<u64>,
    ahora: u64,
    intervalo: u64,
    modo: ModoDeComprobacion,
) -> bool {
    if modo == ModoDeComprobacion::Forzada || !instalado {
        return true;
    }
    match ultima_comprobacion {
        None => true,
        Some(ultima) if ultima > ahora => true,
        Some(ultima) => ahora - ultima >= intervalo,
    }
}

/// Indica si la versión disponible sustituye a la instalada: si no hay
/// ninguna instalada, si la disponible es estrictamente posterior o si, con
/// la misma etiqueta, la huella oficial ha cambiado (ffmpeg publica siempre
/// con la etiqueta `latest`). Nunca se vuelve a una versión anterior.
///
/// # Parámetros
/// - `instalada`: etiqueta y huella sha256 de lo instalado, si lo hay.
/// - `disponible`: etiqueta de la última publicación.
/// - `huella_disponible`: su huella sha256 oficial.
pub fn hay_que_actualizar(
    instalada: Option<(&str, Option<&str>)>,
    disponible: &str,
    huella_disponible: &str,
) -> bool {
    let Some((actual, huella_actual)) = instalada else {
        return true;
    };
    match comparar_versiones(disponible, actual) {
        Ordering::Greater => true,
        Ordering::Equal => huella_actual != Some(huella_disponible),
        Ordering::Less => false,
    }
}

/// Indica si la versión disponible es estrictamente posterior a la
/// instalada, o si no hay ninguna instalada. Es la regla de los componentes
/// con lista firmada: nunca se instala la misma versión otra vez ni una
/// anterior.
pub fn es_posterior(instalada: Option<&str>, disponible: &str) -> bool {
    instalada.is_none_or(|actual| comparar_versiones(disponible, actual) == Ordering::Greater)
}

/// Indica si lo que escribe `--version` es exactamente `etiqueta`, sin los
/// espacios y saltos de línea de los extremos (yt-dlp escribe su versión,
/// que es la etiqueta de su publicación, y un salto de línea).
pub fn version_coincide(salida: &str, etiqueta: &str) -> bool {
    salida.trim() == etiqueta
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

/// La publicación que se acaba de encontrar: su etiqueta, el nombre de su
/// archivo y la huella oficial de ese archivo.
#[derive(Debug, Clone, Copy)]
pub struct Disponible<'a> {
    pub etiqueta: &'a str,
    pub archivo: &'a str,
    pub huella: &'a str,
}

/// Qué hacer con un componente tras encontrar su última publicación, con
/// el estado que hay que escribir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accion {
    /// Lo instalado sigue valiendo: solo se anota la comprobación.
    AlDia(EstadoComponente),
    /// Hay que descargar e instalar la publicación.
    Instalar(EstadoComponente),
}

/// Decide si se instala la publicación disponible y qué estado queda.
///
/// Un componente con lista firmada (`firmada`) no vuelve nunca atrás: ni a
/// una versión anterior ni a la misma con otro archivo, aunque la firma sea
/// válida, porque una lista antigua bien firmada sigue siéndolo. Los demás
/// siguen [`hay_que_actualizar`]. Si lo instalado sigue valiendo y es el
/// mismo archivo oficial (misma etiqueta y huella), se anota su nombre si el
/// estado aún no lo tenía.
#[must_use]
pub fn accion(
    estado: &EstadoComponente,
    instalado: bool,
    disponible: Disponible<'_>,
    firmada: bool,
    ahora: u64,
) -> Accion {
    let version_instalada = estado.version.as_deref().filter(|_| instalado);
    let instalada_con_huella = version_instalada.map(|v| (v, estado.sha256.as_deref()));
    let actualizar = if firmada {
        es_posterior(version_instalada, disponible.etiqueta)
    } else {
        hay_que_actualizar(instalada_con_huella, disponible.etiqueta, disponible.huella)
    };
    if actualizar {
        return Accion::Instalar(EstadoComponente {
            version: Some(disponible.etiqueta.to_string()),
            sha256: Some(disponible.huella.to_string()),
            ultima_comprobacion: Some(ahora),
            archivo: Some(disponible.archivo.to_string()),
        });
    }
    let mismo_archivo =
        instalada_con_huella == Some((disponible.etiqueta, Some(disponible.huella)));
    Accion::AlDia(EstadoComponente {
        ultima_comprobacion: Some(ahora),
        archivo: if mismo_archivo {
            Some(disponible.archivo.to_string())
        } else {
            estado.archivo.clone()
        },
        ..estado.clone()
    })
}

#[cfg(test)]
mod pruebas;
