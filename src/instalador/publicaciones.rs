//! Elección de la publicación y del archivo sin la API de GitHub.
//!
//! La etiqueta sale de la redirección de la página de la última
//! publicación (`<repositorio>/releases/latest` → `<repositorio>/releases/tag/<etiqueta>`,
//! https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases)
//! y el nombre del archivo, del patrón de la configuración o, si tiene
//! comodín, de la lista oficial de huellas de la publicación.
//!
//! Lógica pura: recibe textos y la configuración y devuelve qué descargar,
//! sin tocar la red.

use crate::config::{es_nombre_simple, FormatoHuellas, OrigenComponente, PatronArchivo, UrlHttps};
use crate::errores::{Error, MotivoInvalidez, Resultado};
use crate::plataforma::Plataforma;

use super::lista_huellas;

/// La publicación que hay que consultar: su etiqueta y su lista de huellas.
///
/// Invariante: `etiqueta` es un nombre simple con el prefijo configurado y
/// las direcciones se construyen con `base_descargas` de la configuración,
/// nunca con direcciones recibidas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publicacion {
    /// Etiqueta de la publicación, que es la versión.
    pub etiqueta: String,
    /// Dirección de la lista oficial de huellas.
    pub url_lista_huellas: UrlHttps,
}

/// Lo que hay que descargar para un componente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eleccion {
    /// Etiqueta de la publicación, que es la versión.
    pub etiqueta: String,
    /// Nombre del archivo.
    pub archivo: String,
    /// Dirección del archivo.
    pub url_archivo: UrlHttps,
}

/// Saca la etiqueta del destino de la redirección de la página de la
/// última publicación.
///
/// # Errores
/// [`Error::RedireccionNoValida`] si no hay destino o no es la página de
/// una etiqueta del mismo repositorio, y [`Error::ValorNoValido`] si la
/// etiqueta no es un nombre simple o no empieza por el prefijo configurado.
pub fn etiqueta_de_la_redireccion(
    origen: &OrigenComponente,
    destino: Option<&str>,
) -> Resultado<String> {
    let url = origen.pagina_ultima.como_url().como_texto();
    let no_valida = || Error::RedireccionNoValida {
        url: url.to_string(),
        destino: destino.map(str::to_string),
    };
    let etiqueta = destino
        .ok_or_else(no_valida)?
        .strip_prefix(&origen.pagina_ultima.prefijo_de_etiqueta())
        .ok_or_else(no_valida)?;
    exigir_nombre_simple("etiqueta", etiqueta)?;
    if !etiqueta.starts_with(&origen.prefijo_etiqueta) {
        return Err(Error::ValorNoValido {
            campo: "prefijo_etiqueta".into(),
            valor: etiqueta.to_string(),
            motivo: MotivoInvalidez::NombreRemotoNoValido,
        });
    }
    Ok(etiqueta.to_string())
}

/// La lista de huellas de la publicación con `etiqueta`.
///
/// Si la plantilla de la lista lleva el nombre del archivo, el patrón de la
/// plataforma no puede tener comodín: el archivo se conoce antes de leer la
/// lista.
///
/// # Errores
/// [`Error::ValorNoValido`] si el nombre de la lista no es simple o la
/// configuración pide el archivo y el patrón tiene comodín.
pub fn publicacion(
    origen: &OrigenComponente,
    plataforma: Plataforma,
    etiqueta: String,
) -> Resultado<Publicacion> {
    let patron = origen.patron(plataforma);
    let nombre_lista = if origen.archivo_huellas.depende_del_archivo() {
        let archivo = patron.literal().ok_or_else(|| Error::ValorNoValido {
            campo: "archivo_huellas".into(),
            valor: patron.como_texto().to_string(),
            motivo: MotivoInvalidez::PatronNoValido,
        })?;
        origen.archivo_huellas.para(archivo)
    } else {
        origen.archivo_huellas.para("")
    };
    exigir_nombre_simple("archivo_huellas", &nombre_lista)?;
    Ok(Publicacion {
        url_lista_huellas: direccion(origen, &etiqueta, &nombre_lista)?,
        etiqueta,
    })
}

/// Elige el archivo de la plataforma: el del patrón si no tiene comodín o,
/// si lo tiene, el único de la lista de huellas que encaje.
///
/// # Errores
/// [`Error::SinPublicacionCompatible`] si no hay exactamente un archivo que
/// encaje y [`Error::ValorNoValido`] si el nombre no es simple.
pub fn elegir(
    origen: &OrigenComponente,
    plataforma: Plataforma,
    publicacion: &Publicacion,
    lista: &str,
) -> Resultado<Eleccion> {
    let patron = origen.patron(plataforma);
    let archivo = match patron.literal() {
        Some(literal) => literal.to_string(),
        None => unico_que_encaja(patron, origen.formato_huellas, lista).ok_or_else(|| {
            Error::SinPublicacionCompatible {
                url: publicacion.url_lista_huellas.como_texto().to_string(),
                patron: patron.como_texto().to_string(),
            }
        })?,
    };
    exigir_nombre_simple("archivo", &archivo)?;
    Ok(Eleccion {
        url_archivo: direccion(origen, &publicacion.etiqueta, &archivo)?,
        etiqueta: publicacion.etiqueta.clone(),
        archivo,
    })
}

/// El único nombre de la lista que encaja con el patrón, si hay uno solo.
fn unico_que_encaja(
    patron: &PatronArchivo,
    formato: FormatoHuellas,
    lista: &str,
) -> Option<String> {
    let mut encajan = lista_huellas::nombres(lista, formato)
        .into_iter()
        .filter(|nombre| patron.encaja(nombre));
    let primero = encajan.next()?;
    encajan.next().is_none().then(|| primero.to_string())
}

/// `base_descargas/<etiqueta>/<nombre>`.
fn direccion(origen: &OrigenComponente, etiqueta: &str, nombre: &str) -> Resultado<UrlHttps> {
    let base = origen.base_descargas.como_texto().trim_end_matches('/');
    UrlHttps::try_from(format!("{base}/{etiqueta}/{nombre}"))
}

/// Símbolos que, además de letras y cifras ASCII, admiten las etiquetas y
/// los nombres de archivo que llegan de GitHub. Bastan para los de los tres
/// componentes (`2026.12.06`, `v2.9.8`, `latest`,
/// `ffmpeg-n8.1-latest-win64-gpl-8.1.zip`) y dejan fuera todo lo que cambia
/// el sentido de una dirección (`/`, `?`, `#`, `%`).
const SIMBOLOS_DE_NOMBRE_REMOTO: [char; 4] = ['.', '_', '-', '+'];

/// Nombre simple hecho solo de letras y cifras ASCII y
/// [`SIMBOLOS_DE_NOMBRE_REMOTO`].
fn es_nombre_remoto_valido(valor: &str) -> bool {
    es_nombre_simple(valor)
        && valor
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || SIMBOLOS_DE_NOMBRE_REMOTO.contains(&c))
}

fn exigir_nombre_simple(campo: &str, valor: &str) -> Resultado<()> {
    if es_nombre_remoto_valido(valor) {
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
