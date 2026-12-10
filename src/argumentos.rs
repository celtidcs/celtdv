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
use std::path::Path;

pub use crate::peticion::{
    Calidad, Formato, PeticionDescarga, Resolucion, RutasHerramientas, UrlVideo,
};

/// Plantilla de nombre de archivo de salida de yt-dlp para el audio: título
/// y extensión (apartado «OUTPUT TEMPLATE» del README de yt-dlp). Es solo
/// el nombre: la carpeta va aparte, en `-P`, para que un `%` de la ruta del
/// usuario no se interprete como plantilla.
pub const PLANTILLA_NOMBRE_SALIDA: &str = "%(title)s.%(ext)s";

/// Partes del nombre de un vídeo, «<título> [<resolución>].<extensión>»
/// (orden del autor del 2026-12-09: cada calidad en su propio archivo, así
/// que pedir otra resolución del mismo vídeo nunca choca con la anterior).
const NOMBRE_VIDEO_ANTES: &str = "%(title)s [";
const NOMBRE_VIDEO_DESPUES: &str = "].%(ext)s";

/// Letra que sigue a la altura en la resolución del nombre: «1080p».
const SUFIJO_ALTURA: &str = "p";

/// Resolución del nombre cuando no se elige una exacta (mejor disponible o
/// máximo de una lista): la que yt-dlp descarga de verdad. `height` y `fps`
/// son campos del formato elegido («All the fields in Filtering Formats can
/// also be used», README de yt-dlp, «OUTPUT TEMPLATE»); al juntar vídeo y
/// audio, yt-dlp copia los del vídeo (función `_merge` de
/// <https://github.com/yt-dlp/yt-dlp/blob/2026.12.06/yt_dlp/YoutubeDL.py>).
/// `&{}p|audio` escribe la altura seguida de «p» o, si el formato no tiene
/// altura porque es solo audio (un sitio de música), «audio»; `&{:.0f}|`
/// escribe los fps sin decimales si se conocen y nada si no
/// («Replacement» y «Default», mismo apartado del README). Sin la
/// sustitución, yt-dlp escribiría «NA» donde falta la altura.
const RESOLUCION_SEGUN_YT_DLP: &str = "%(height&{}p|audio)s%(fps&{:.0f}|)s";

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

/// Argumentos de ffmpeg para el cambio de contenedor de yt-dlp
/// (`--postprocessor-args`, forma «NOMBRE+PROGRAMA_i:ARGUMENTOS», que los
/// pone delante del archivo de entrada; README de yt-dlp, «Post-Processing
/// Options»). `-fflags +genpts` genera las marcas de tiempo que faltan
/// (https://ffmpeg.org/ffmpeg-formats.html#Format-Options): sin ellas,
/// un avi DivX como el de archive.org BigBuckBunny_328 no se puede pasar a
/// mkv («Can't write packet with unknown timestamp») y quedaba a medias.
/// Solo cambia las marcas, nunca recodifica.
const ARGUMENTOS_DEL_CAMBIO_DE_CONTENEDOR: &str = "VideoRemuxer+ffmpeg_i:-fflags +genpts";

/// Selector de formato: mejor pista de vídeo más mejor audio o, si no hay
/// pistas separadas, el mejor archivo combinado (README de yt-dlp,
/// «FORMAT SELECTION»). No se restringe a mp4.
const SELECTOR_MEJOR: &str = "bv*+ba/b";

/// Plantilla de `--print-to-file` para anotar la ruta final de cada archivo
/// descargado, ya movido a su sitio (README de yt-dlp, «--print»).
const PLANTILLA_RUTA_FINAL: &str = "after_move:filepath";

/// Motor de JavaScript que yt-dlp usará (https://github.com/yt-dlp/yt-dlp/wiki/EJS).
const MOTOR_JAVASCRIPT: &str = "deno";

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
    construir_con(peticion, herramientas, &[], NombreDeSalida::Titulo)
}

/// Como [`construir`], con `opciones_extra` justo antes de `--` y la URL.
/// Las opciones las pone el código, nunca el usuario: solo existe para las
/// pruebas (característica `pruebas-de-red`), que alargan la descarga.
#[cfg(any(test, feature = "pruebas-de-red"))]
pub fn construir_con_opciones(
    peticion: &PeticionDescarga,
    herramientas: &RutasHerramientas,
    opciones_extra: &[OsString],
) -> Vec<OsString> {
    construir_con(
        peticion,
        herramientas,
        opciones_extra,
        NombreDeSalida::Titulo,
    )
}

/// Construye los argumentos con `opciones_extra` (vacías en el programa) y
/// el archivo nombrado según `nombre`.
pub(crate) fn construir_con(
    peticion: &PeticionDescarga,
    herramientas: &RutasHerramientas,
    opciones_extra: &[OsString],
    nombre: NombreDeSalida,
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
    args.push(plantilla_de(peticion.formato, nombre).into());
    args.extend(opciones_extra.iter().cloned());
    args.push("--".into());
    args.push(peticion.url.como_texto().into());
    args
}

/// Cómo se nombra el archivo descargado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NombreDeSalida {
    /// Con el título y, en el vídeo, la resolución: el nombre de siempre.
    Titulo,
    /// Además con el identificador que el sitio da al vídeo, para no
    /// confundirlo con un archivo del mismo nombre que salió de otra fuente.
    ConIdentificador,
}

/// Lo que se añade al nombre con [`NombreDeSalida::ConIdentificador`]: el
/// campo `id` de la plantilla de salida de yt-dlp
/// (<https://github.com/yt-dlp/yt-dlp/blob/2026.12.06/README.md#output-template>).
const IDENTIFICADOR_DEL_NOMBRE: &str = " [%(id)s]";

/// Final de todas las plantillas: la extensión que decide yt-dlp.
const EXTENSION_DEL_NOMBRE: &str = ".%(ext)s";

/// Plantilla del nombre según `nombre`: la de [`plantilla_nombre_salida`]
/// o la misma con el identificador justo antes de la extensión, por
/// ejemplo «Título [abc123].mp3». Lógica pura.
#[must_use]
pub fn plantilla_de(formato: Formato, nombre: NombreDeSalida) -> String {
    let plantilla = plantilla_nombre_salida(formato);
    match (nombre, plantilla.strip_suffix(EXTENSION_DEL_NOMBRE)) {
        (NombreDeSalida::ConIdentificador, Some(inicio)) => {
            format!("{inicio}{IDENTIFICADOR_DEL_NOMBRE}{EXTENSION_DEL_NOMBRE}")
        }
        _ => plantilla,
    }
}

/// Plantilla del nombre del archivo de salida. El audio se llama como el
/// título; el vídeo lleva además la resolución entre corchetes: la elegida
/// si es exacta («Título [1080p60].mkv», o «[1080p]» si no se conocen los
/// fps) y, si no, la que yt-dlp descarga. Dos resoluciones distintas del
/// mismo vídeo dan dos nombres distintos. Lógica pura.
#[must_use]
pub fn plantilla_nombre_salida(formato: Formato) -> String {
    match formato {
        Formato::Audio => PLANTILLA_NOMBRE_SALIDA.to_string(),
        Formato::Video(calidad) => {
            format!(
                "{NOMBRE_VIDEO_ANTES}{}{NOMBRE_VIDEO_DESPUES}",
                resolucion_del_nombre(calidad)
            )
        }
    }
}

/// Resolución que va en el nombre de un vídeo de esta calidad.
fn resolucion_del_nombre(calidad: Calidad) -> String {
    match calidad {
        Calidad::Exacta(Resolucion {
            alto,
            fps: Some(fps),
        }) => {
            format!("{alto}{SUFIJO_ALTURA}{fps}")
        }
        Calidad::Exacta(Resolucion { alto, fps: None }) => format!("{alto}{SUFIJO_ALTURA}"),
        Calidad::Mejor | Calidad::Maxima(_) => RESOLUCION_SEGUN_YT_DLP.to_string(),
    }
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
                "--postprocessor-args".into(),
                ARGUMENTOS_DEL_CAMBIO_DE_CONTENEDOR.into(),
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
