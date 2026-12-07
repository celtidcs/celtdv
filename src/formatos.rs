//! Análisis de la información que devuelve yt-dlp con `--dump-single-json`
//! y `--flat-playlist`: las resoluciones reales de un vídeo o las entradas
//! de una lista de reproducción.
//!
//! Lógica pura: recibe el texto JSON, sin red ni procesos.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::argumentos::{Resolucion, UrlVideo};
use crate::errores::{Error, Resultado};

/// Valor de `vcodec` con el que yt-dlp marca los formatos sin vídeo.
const SIN_CODEC: &str = "none";

/// Extensión de los mosaicos de miniaturas («storyboards»), que yt-dlp
/// publica como formatos de imagen y no son vídeo.
const EXTENSION_MOSAICO: &str = "mhtml";

/// Valor de `_type` de una lista de reproducción.
const TIPO_LISTA: &str = "playlist";

/// Lo que hay detrás de una URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InfoConsulta {
    /// Un vídeo con sus resoluciones reales, de mayor a menor y sin
    /// duplicados.
    Video {
        titulo: String,
        resoluciones: Vec<Resolucion>,
    },
    /// Una lista de reproducción con sus entradas, en orden.
    Lista {
        titulo: String,
        entradas: Vec<EntradaLista>,
    },
}

/// Vídeo de una lista de reproducción.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaLista {
    /// Título (o el identificador si la lista no lo trae).
    pub titulo: String,
    /// URL del vídeo.
    pub url: UrlVideo,
}

#[derive(Deserialize)]
struct InfoJson {
    #[serde(rename = "_type")]
    tipo: Option<String>,
    id: Option<String>,
    title: Option<String>,
    #[serde(default)]
    formats: Vec<FormatoJson>,
    #[serde(default)]
    entries: Vec<EntradaJson>,
}

#[derive(Deserialize)]
struct FormatoJson {
    vcodec: Option<String>,
    ext: Option<String>,
    height: Option<f64>,
    fps: Option<f64>,
}

#[derive(Deserialize)]
struct EntradaJson {
    id: Option<String>,
    title: Option<String>,
    url: Option<String>,
}

/// Analiza la salida JSON de yt-dlp.
///
/// # Errores
/// [`Error::RespuestaApiNoValida`] si el texto no es el JSON esperado.
pub fn analizar(texto: &str) -> Resultado<InfoConsulta> {
    let info: InfoJson = serde_json::from_str(texto).map_err(|e| Error::RespuestaApiNoValida {
        url: "yt-dlp --dump-single-json".into(),
        detalle: e.to_string(),
    })?;
    let titulo = info
        .title
        .clone()
        .or_else(|| info.id.clone())
        .unwrap_or_default();
    if info.tipo.as_deref() == Some(TIPO_LISTA) {
        return Ok(InfoConsulta::Lista {
            titulo,
            entradas: entradas(&info.entries),
        });
    }
    Ok(InfoConsulta::Video {
        titulo,
        resoluciones: resoluciones(&info.formats),
    })
}

/// Resoluciones de vídeo, sin duplicados y de mayor a menor (altura y,
/// a igual altura, fps).
fn resoluciones(formatos: &[FormatoJson]) -> Vec<Resolucion> {
    let unicas: BTreeSet<Resolucion> = formatos
        .iter()
        .filter(|f| f.vcodec.as_deref() != Some(SIN_CODEC))
        .filter(|f| f.ext.as_deref() != Some(EXTENSION_MOSAICO))
        .filter_map(|f| {
            let alto = entero_positivo(f.height?)?;
            Some(Resolucion {
                alto,
                fps: f.fps.and_then(|fps| entero_positivo(fps.ceil())),
            })
        })
        .collect();
    unicas.into_iter().rev().collect()
}

/// Convierte un número de JSON en entero positivo, si lo es.
fn entero_positivo(valor: f64) -> Option<u32> {
    let valido = valor.is_finite() && (1.0..=f64::from(u32::MAX)).contains(&valor);
    // La conversión es exacta: el valor es finito, entero o redondeado por
    // `ceil`, y está dentro del rango de u32.
    valido.then_some(valor as u32)
}

/// Entradas con URL válida; las que no la tienen se omiten.
fn entradas(entradas: &[EntradaJson]) -> Vec<EntradaLista> {
    entradas
        .iter()
        .filter_map(|e| {
            let url = UrlVideo::nueva(e.url.as_deref()?).ok()?;
            let titulo = e
                .title
                .clone()
                .or_else(|| e.id.clone())
                .unwrap_or_else(|| url.como_texto().to_string());
            Some(EntradaLista { titulo, url })
        })
        .collect()
}

#[cfg(test)]
mod pruebas;
