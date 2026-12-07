//! Elección de la publicación y del archivo a partir de la respuesta de la
//! API de publicaciones de GitHub
//! (https://docs.github.com/rest/releases/releases#list-releases).
//!
//! Lógica pura: recibe el texto JSON y la configuración y devuelve qué
//! descargar, sin tocar la red.

use serde::Deserialize;

use crate::config::{es_nombre_simple, OrigenComponente, UrlHttps};
use crate::errores::{Error, MotivoInvalidez, Resultado};
use crate::plataforma::Plataforma;

/// Campos que se usan de cada publicación.
#[derive(Debug, Clone, Deserialize)]
pub struct Publicacion {
    /// Etiqueta (por ejemplo, `2026.12.06`).
    pub tag_name: String,
    /// Borrador: nunca se usa.
    #[serde(default)]
    pub draft: bool,
    /// Publicación previa: nunca se usa.
    #[serde(default)]
    pub prerelease: bool,
    /// Archivos publicados.
    #[serde(default)]
    pub assets: Vec<ArchivoPublicado>,
}

/// Archivo de una publicación.
#[derive(Debug, Clone, Deserialize)]
pub struct ArchivoPublicado {
    /// Nombre del archivo.
    pub name: String,
}

/// Lo que hay que descargar para un componente.
///
/// Invariante: `etiqueta` y `archivo` son nombres simples y las direcciones
/// se han construido a partir de `base_descargas` de la configuración, no
/// de direcciones recibidas de la API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eleccion {
    /// Etiqueta de la publicación, que es la versión.
    pub etiqueta: String,
    /// Nombre del archivo.
    pub archivo: String,
    /// Dirección del archivo.
    pub url_archivo: UrlHttps,
    /// Nombre de la lista oficial de huellas.
    pub nombre_lista_huellas: String,
    /// Dirección de la lista oficial de huellas.
    pub url_lista_huellas: UrlHttps,
}

/// Interpreta la respuesta JSON de la API.
///
/// # Errores
/// [`Error::RespuestaApiNoValida`] si no es una lista de publicaciones.
pub fn interpretar(texto: &str, url: &str) -> Resultado<Vec<Publicacion>> {
    serde_json::from_str(texto).map_err(|e| Error::RespuestaApiNoValida {
        url: url.to_string(),
        detalle: e.to_string(),
    })
}

/// Elige la publicación más reciente (la API las devuelve de la más
/// reciente a la más antigua) que no sea borrador ni previa, cuya etiqueta
/// empiece por el prefijo configurado y que tenga un archivo que encaje con
/// el patrón de la plataforma.
///
/// # Errores
/// [`Error::SinPublicacionCompatible`] si ninguna sirve y
/// [`Error::ValorNoValido`] si la etiqueta o el archivo elegidos no son
/// nombres simples.
pub fn elegir(
    publicaciones: &[Publicacion],
    origen: &OrigenComponente,
    plataforma: Plataforma,
) -> Resultado<Eleccion> {
    let patron = origen.patron(plataforma);
    let (publicacion, archivo) = publicaciones
        .iter()
        .filter(|p| !p.draft && !p.prerelease)
        .filter(|p| p.tag_name.starts_with(&origen.prefijo_etiqueta))
        .find_map(|p| {
            p.assets
                .iter()
                .find(|a| patron.encaja(&a.name))
                .map(|a| (p, a.name.clone()))
        })
        .ok_or_else(|| Error::SinPublicacionCompatible {
            url: origen.api_releases.como_texto().to_string(),
            patron: patron.como_texto().to_string(),
        })?;
    exigir_nombre_simple("tag_name", &publicacion.tag_name)?;
    exigir_nombre_simple("assets.name", &archivo)?;

    let nombre_lista_huellas = origen.archivo_huellas.para(&archivo);
    exigir_nombre_simple("archivo_huellas", &nombre_lista_huellas)?;
    let base = origen.base_descargas.como_texto().trim_end_matches('/');
    let etiqueta = publicacion.tag_name.clone();
    Ok(Eleccion {
        url_archivo: UrlHttps::try_from(format!("{base}/{etiqueta}/{archivo}"))?,
        url_lista_huellas: UrlHttps::try_from(format!("{base}/{etiqueta}/{nombre_lista_huellas}"))?,
        etiqueta,
        archivo,
        nombre_lista_huellas,
    })
}

fn exigir_nombre_simple(campo: &str, valor: &str) -> Resultado<()> {
    if es_nombre_simple(valor) {
        return Ok(());
    }
    Err(Error::ValorNoValido {
        campo: campo.to_string(),
        valor: valor.to_string(),
        motivo: MotivoInvalidez::NombreRemotoNoValido,
    })
}

#[cfg(test)]
mod pruebas;
