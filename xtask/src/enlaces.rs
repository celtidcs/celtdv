//! Archivos que nombra la documentación del paquete.
//!
//! La documentación está escrita en prosa, sin enlaces de Markdown: los
//! documentos se nombran por su ruta, como `documentation/usage.md`.
//! `probar-paquete` comprueba con [`referencias_rotas`] que cada archivo que
//! nombra el README (y cada uno de los demás documentos) está dentro del
//! paquete.

use std::fs;
use std::path::{Component, Path};

use crate::empaquetar::error_disco;
use crate::Resultado;

/// Terminaciones de los archivos del paquete que nombra la documentación.
const TERMINACIONES_REFERIDAS: [&str; 3] = [".md", ".sh", ".ps1"];

/// Indica si un carácter puede formar parte de una ruta escrita en prosa.
fn es_de_ruta(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '/' | '-' | '_')
}

/// Rutas relativas de archivos que nombra un texto en prosa. Una ruta es una
/// palabra hecha de letras, cifras, puntos, barras, guiones y guiones bajos
/// que termina en una de [`TERMINACIONES_REFERIDAS`]; el punto final de una
/// frase no cuenta. Las direcciones web y las rutas absolutas no se
/// devuelven: al cortar por los dos puntos, su parte de ruta empieza por
/// barra. Lógica pura.
pub fn referencias(texto: &str) -> Vec<String> {
    texto
        .split(|c: char| !es_de_ruta(c))
        .map(|palabra| palabra.trim_end_matches('.'))
        .filter(|palabra| !palabra.starts_with('/'))
        .filter(|palabra| {
            TERMINACIONES_REFERIDAS.iter().any(|terminacion| {
                palabra.len() > terminacion.len() && palabra.ends_with(terminacion)
            })
        })
        .map(str::to_string)
        .collect()
}

/// Indica si `ruta` está dentro de `raiz` sin salir de ella con `..`.
fn dentro_de(raiz: &Path, ruta: &Path) -> bool {
    ruta.strip_prefix(raiz).is_ok_and(|relativa| {
        relativa
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
    })
}

/// Archivos que nombra `documento` y que no están en el paquete. Cada ruta
/// se busca desde la raíz del paquete y desde la carpeta del documento; vale
/// si está en alguna de las dos sin salir de `raiz`.
pub fn referencias_rotas(raiz: &Path, documento: &Path) -> Resultado<Vec<String>> {
    let texto = fs::read_to_string(documento).map_err(|e| error_disco(documento, &e))?;
    let carpeta = documento.parent().unwrap_or(raiz);
    let mut rotas = Vec::new();
    for referencia in referencias(&texto) {
        let existe = [raiz.join(&referencia), carpeta.join(&referencia)]
            .iter()
            .any(|ruta| dentro_de(raiz, ruta) && ruta.is_file());
        if !existe {
            rotas.push(format!("{}: {referencia}", documento.display()));
        }
    }
    Ok(rotas)
}

#[cfg(test)]
mod pruebas;
