//! Lo que pide el usuario: la URL validada, el formato y la calidad, y la
//! petición de descarga completa. Son tipos de dominio que usa todo el
//! programa; la línea de órdenes de yt-dlp se construye aparte, en
//! [`crate::argumentos`].

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::carpeta_destino::CarpetaDestino;
use crate::errores::{Error, MotivoInvalidez, Resultado};

/// Esquemas aceptados en la URL del vídeo.
const ESQUEMAS_URL_VIDEO: [&str; 2] = ["https://", "http://"];

/// Resolución real de un vídeo: altura en líneas y fotogramas por segundo
/// redondeados hacia arriba (si yt-dlp los conoce).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Resolucion {
    /// Altura en líneas.
    pub alto: u32,
    /// Fotogramas por segundo, redondeados hacia arriba.
    pub fps: Option<u32>,
}

/// Calidad de vídeo pedida.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Calidad {
    /// La mayor resolución real disponible, en cualquier contenedor.
    Mejor,
    /// Exactamente esta resolución (elegida de la lista del vídeo).
    Exacta(Resolucion),
    /// Como máximo esta altura (listas de reproducción: cada vídeo tiene la
    /// suya).
    Maxima(u32),
}

/// Qué quiere descargar el usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Formato {
    /// Vídeo con la calidad indicada, siempre en mkv y sin recodificar.
    Video(Calidad),
    /// Solo el audio, en mp3.
    Audio,
}

/// URL de vídeo validada: empieza por `http://` o `https://` y no tiene
/// espacios ni caracteres de control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlVideo(String);

impl UrlVideo {
    /// Valida la URL escrita por el usuario (se recortan los espacios de
    /// los extremos).
    ///
    /// # Errores
    /// [`Error::ValorNoValido`] con [`MotivoInvalidez::UrlVideoMalFormada`].
    pub fn nueva(texto: &str) -> Resultado<Self> {
        let recortada = texto.trim();
        let con_esquema = ESQUEMAS_URL_VIDEO
            .iter()
            .any(|e| recortada.len() > e.len() && recortada.starts_with(e));
        let limpia = !recortada
            .chars()
            .any(|c| c.is_whitespace() || c.is_control());
        if !(con_esquema && limpia) {
            return Err(Error::ValorNoValido {
                campo: "url".into(),
                valor: texto.to_string(),
                motivo: MotivoInvalidez::UrlVideoMalFormada,
            });
        }
        Ok(Self(recortada.to_string()))
    }

    /// Devuelve la URL.
    pub fn como_texto(&self) -> &str {
        &self.0
    }
}

/// Rutas absolutas de las herramientas portables que necesita yt-dlp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RutasHerramientas {
    /// Carpeta que contiene ffmpeg y ffprobe.
    pub carpeta_ffmpeg: PathBuf,
    /// Binario de deno.
    pub deno: PathBuf,
    /// Caché de yt-dlp.
    pub cache_ytdlp: PathBuf,
    /// Archivo donde yt-dlp anota la ruta final de cada descarga.
    pub archivo_rutas_finales: PathBuf,
}

/// Petición de descarga completa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeticionDescarga {
    /// URL validada.
    pub url: UrlVideo,
    /// Carpeta donde se guarda el resultado, ya validada.
    pub carpeta_destino: CarpetaDestino,
    /// Formato elegido.
    pub formato: Formato,
}
