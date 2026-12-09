//! Construcción de los argumentos de yt-dlp.
//!
//! Lógica pura: recibe la petición del usuario y las rutas de las
//! herramientas y devuelve la lista de argumentos, sin lanzar nada. Los
//! argumentos se pasan uno a uno al proceso (nunca se concatenan en una
//! orden de consola), y la URL va detrás de `--` para que yt-dlp no pueda
//! interpretarla como una opción.
//!
//! Opciones usadas, según https://github.com/yt-dlp/yt-dlp/blob/2026.12.06/README.md

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::carpeta_destino::CarpetaDestino;
use crate::errores::{Error, MotivoInvalidez, Resultado};

/// Plantilla de nombre de archivo de salida de yt-dlp: título y extensión
/// (apartado «OUTPUT TEMPLATE» del README de yt-dlp). Es solo el nombre: la
/// carpeta va aparte, en `-P`, para que un `%` de la ruta del usuario no
/// se interprete como plantilla.
pub const PLANTILLA_NOMBRE_SALIDA: &str = "%(title)s.%(ext)s";

/// Signo de las plantillas de yt-dlp; doblado (`%%`) es un `%` literal
/// (README de yt-dlp, «OUTPUT TEMPLATE»).
const SIGNO_PLANTILLA: &str = "%";
const SIGNO_PLANTILLA_LITERAL: &str = "%%";

/// Formato de audio al extraer (opción `--audio-format`).
const FORMATO_AUDIO: &str = "mp3";

/// Calidad de audio de `--audio-quality`: 0 es la mejor en la escala VBR
/// 0-10 de yt-dlp.
const CALIDAD_AUDIO_MEJOR: &str = "0";

/// Contenedor de todo vídeo descargado: mkv, que admite cualquier códec
/// de vídeo y de audio, así que juntar o cambiar de contenedor nunca
/// obliga a recodificar (orden del autor del 2026-12-07). Se usa en
/// `--merge-output-format` («Containers that may be used when merging
/// formats», README de yt-dlp, «Post-Processing Options») y en
/// `--remux-video` («Remux the video into another container if
/// necessary»), para que también el vídeo que llega en un solo archivo
/// acabe en mkv. Nunca se usa `--recode-video`, que recodifica.
pub const CONTENEDOR_VIDEO: &str = "mkv";

/// Selector de formato: mejor pista de vídeo más mejor audio o, si no hay
/// pistas separadas, el mejor archivo combinado (README de yt-dlp,
/// «FORMAT SELECTION»). No se restringe a mp4.
const SELECTOR_MEJOR: &str = "bv*+ba/b";

/// Plantilla de `--print-to-file` para anotar la ruta final de cada archivo
/// descargado, ya movido a su sitio (README de yt-dlp, «--print»).
const PLANTILLA_RUTA_FINAL: &str = "after_move:filepath";

/// Motor de JavaScript que yt-dlp usará (https://github.com/yt-dlp/yt-dlp/wiki/EJS).
const MOTOR_JAVASCRIPT: &str = "deno";

/// Esquemas aceptados en la URL del vídeo.
const ESQUEMAS_URL_VIDEO: [&str; 2] = ["https://", "http://"];

/// Resolución real de un vídeo: altura en líneas y fotogramas por segundo
/// redondeados hacia arriba (si yt-dlp los conoce).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Resolucion {
    /// Altura en líneas.
    pub alto: u32,
    /// Fotogramas por segundo, redondeados hacia arriba.
    pub fps: Option<u32>,
}

/// Calidad de vídeo pedida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Comienzo de la línea con que yt-dlp anuncia cada `--print-to-file`
/// («[info] Writing '<plantilla>' to: <archivo>», función `print_to_file`
/// de https://github.com/yt-dlp/yt-dlp/blob/master/yt_dlp/YoutubeDL.py).
const AVISO_DE_PRINT_TO_FILE: &str = "[info] Writing ";

/// Separador entre la plantilla y el archivo en esa línea.
const SEPARADOR_DEL_ARCHIVO: &str = " to: ";

/// Indica si `linea` es el aviso interno de yt-dlp de que escribe en
/// `archivo_rutas_finales`, que no interesa al usuario. Se compara el
/// nombre del archivo, no la ruta entera, porque yt-dlp puede escribirla de
/// otra forma. Lógica pura.
pub fn es_linea_interna(linea: &str, archivo_rutas_finales: &Path) -> bool {
    let Some(resto) = linea.trim_end().strip_prefix(AVISO_DE_PRINT_TO_FILE) else {
        return false;
    };
    let Some(nombre) = archivo_rutas_finales.file_name() else {
        return false;
    };
    resto
        .rsplit_once(SEPARADOR_DEL_ARCHIVO)
        .is_some_and(|(_, archivo)| Path::new(archivo).file_name() == Some(nombre))
}

/// Ruta escrita como plantilla de yt-dlp literal: cada `%` se dobla. Se usa
/// en el archivo de `--print-to-file`, que yt-dlp trata como plantilla
/// («FILE uses the same syntax as the output template», README de yt-dlp).
pub fn ruta_como_plantilla_literal(ruta: &Path) -> OsString {
    ruta.to_string_lossy()
        .replace(SIGNO_PLANTILLA, SIGNO_PLANTILLA_LITERAL)
        .into()
}

/// Construye los argumentos de yt-dlp para una petición.
///
/// # Parámetros
/// - `peticion`: qué descargar y dónde.
/// - `herramientas`: rutas absolutas de ffmpeg, deno, la caché y el archivo
///   de rutas finales.
///
/// # Devuelve
/// La lista de argumentos, en orden, con la URL al final tras `--`.
pub fn construir(peticion: &PeticionDescarga, herramientas: &RutasHerramientas) -> Vec<OsString> {
    construir_con_opciones(peticion, herramientas, &[])
}

/// Como [`construir`], con `opciones_extra` justo antes de `--` y la URL.
/// Las opciones las pone el código, nunca el usuario: las pruebas de
/// integración las usan para que la descarga dure lo suficiente.
pub fn construir_con_opciones(
    peticion: &PeticionDescarga,
    herramientas: &RutasHerramientas,
    opciones_extra: &[OsString],
) -> Vec<OsString> {
    let mut args = argumentos_comunes(herramientas);
    args.push("--no-playlist".into());
    args.push("--print-to-file".into());
    args.push(PLANTILLA_RUTA_FINAL.into());
    args.push(ruta_como_plantilla_literal(
        &herramientas.archivo_rutas_finales,
    ));
    args.extend(argumentos_de_formato(peticion.formato));
    args.push("-P".into());
    args.push(peticion.carpeta_destino.ruta().as_os_str().to_os_string());
    args.push("-o".into());
    args.push(PLANTILLA_NOMBRE_SALIDA.into());
    args.extend(opciones_extra.iter().cloned());
    args.push("--".into());
    args.push(peticion.url.como_texto().into());
    args
}

/// Construye los argumentos para consultar, sin descargar, la información
/// de una URL: un vídeo con sus formatos o una lista de reproducción con
/// sus entradas (`-J` con `--flat-playlist`, README de yt-dlp).
pub fn construir_consulta(url: &UrlVideo, herramientas: &RutasHerramientas) -> Vec<OsString> {
    let mut args = argumentos_comunes(herramientas);
    args.extend([
        "--dump-single-json".into(),
        "--flat-playlist".into(),
        "--".into(),
        url.como_texto().into(),
    ]);
    args
}

/// Argumentos comunes: salida por líneas, sin configuración del usuario
/// (portable) y rutas de las herramientas.
fn argumentos_comunes(herramientas: &RutasHerramientas) -> Vec<OsString> {
    let mut motor = OsString::from(format!("{MOTOR_JAVASCRIPT}:"));
    motor.push(herramientas.deno.as_os_str());
    vec![
        "--ignore-config".into(),
        "--newline".into(),
        "--cache-dir".into(),
        herramientas.cache_ytdlp.clone().into_os_string(),
        "--ffmpeg-location".into(),
        herramientas.carpeta_ffmpeg.clone().into_os_string(),
        "--no-js-runtimes".into(),
        "--js-runtimes".into(),
        motor,
    ]
}

/// Argumentos propios del formato elegido.
fn argumentos_de_formato(formato: Formato) -> Vec<OsString> {
    match formato {
        Formato::Audio => vec![
            "-x".into(),
            "--audio-format".into(),
            FORMATO_AUDIO.into(),
            "--audio-quality".into(),
            CALIDAD_AUDIO_MEJOR.into(),
        ],
        Formato::Video(calidad) => {
            let mut args: Vec<OsString> = vec!["-f".into(), selector_de_video(calidad).into()];
            if let Calidad::Maxima(alto) = calidad {
                args.push("-S".into());
                args.push(format!("res:{alto}").into());
            }
            args.extend([
                "--merge-output-format".into(),
                CONTENEDOR_VIDEO.into(),
                "--remux-video".into(),
                CONTENEDOR_VIDEO.into(),
            ]);
            args
        }
    }
}

/// Selector `-f` para una calidad.
///
/// - Mejor: [`SELECTOR_MEJOR`], con la ordenación por defecto de yt-dlp
///   (resolución y fps más altos primero).
/// - Exacta: pistas con esa altura exacta y, si se conocen los fps, como
///   mucho esos fps (`<=?` admite formatos sin fps conocido); la ordenación
///   por defecto elige los fps más altos dentro del límite.
/// - Máxima: [`SELECTOR_MEJOR`] y la ordenación `-S res:N` (la mayor altura
///   que no pase de N).
pub fn selector_de_video(calidad: Calidad) -> String {
    match calidad {
        Calidad::Mejor | Calidad::Maxima(_) => SELECTOR_MEJOR.to_string(),
        Calidad::Exacta(r) => {
            let filtro = match r.fps {
                Some(fps) => format!("[height={}][fps<=?{fps}]", r.alto),
                None => format!("[height={}]", r.alto),
            };
            format!("bv*{filtro}+ba/b{filtro}")
        }
    }
}

#[cfg(test)]
mod pruebas;
