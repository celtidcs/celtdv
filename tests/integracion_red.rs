//! Pruebas de integración con red. Se ejecutan a mano:
//!
//! ```text
//! cargo test --test integracion_red --features pruebas-de-red -- --ignored --nocapture
//! ```
//!
//! Instala yt-dlp, ffmpeg y deno en una carpeta temporal portable (con
//! verificación de las huellas sha256 oficiales), descarga un vídeo corto
//! de dominio público en audio mp3 (en una carpeta cuyo nombre parece una
//! plantilla de yt-dlp, para comprobar que no se interpreta), consulta sus
//! resoluciones reales, descarga la de [`ALTURA_PEDIDA`] líneas y comprueba
//! su altura con ffprobe, y descarga «Mejor disponible» completa y comprueba
//! con ffprobe que el archivo es válido. Los dos vídeos tienen que salir en
//! mkv: extensión `.mkv` y cabecera Matroska con el tipo de documento
//! «matroska» (un webm también es Matroska, pero su tipo es «webm»). Tras
//! cada descarga, en su carpeta solo queda el archivo final.
//!
//! Otra prueba detiene una descarga con un ffmpeg vivo y comprueba que no
//! quedan archivos a medias ni procesos de yt-dlp, ffmpeg o deno lanzados
//! por ella. Para que la descarga no termine antes de detenerla y tenga un
//! hijo real, yt-dlp descarga con ffmpeg a la velocidad de reproducción
//! (`--downloader ffmpeg --downloader-args ffmpeg_i:-re`, README de yt-dlp,
//! «--downloader» y «--downloader-args»).
//!
//! Vídeo por defecto: «NASA-Mars2020Rover-FirstTestDrive-20191217.webm»,
//! 59,6 s, dominio público (obra de la NASA), en Wikimedia Commons:
//! https://commons.wikimedia.org/wiki/File:NASA-Mars2020Rover-FirstTestDrive-20191217.webm
//! Se puede cambiar con la variable de entorno `CELTDV_URL_PRUEBA`.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use celtdv::argumentos::{Calidad, Formato, PeticionDescarga, Resolucion, UrlVideo};
use celtdv::carpeta_destino::CarpetaDestino;
use celtdv::formatos::InfoConsulta;
use celtdv::historial::{EntradaHistorial, FormatoAnotado, ResultadoDescarga};
use celtdv::instalador::ResultadoComprobacion;
use celtdv::plataforma::Componente;
use celtdv::proceso::{ControlProceso, LineaSalida, ReceptorLineas};
use celtdv::servicio::Contexto;

/// Vídeo de dominio público usado si no se indica otro.
const URL_POR_DEFECTO: &str =
    "https://commons.wikimedia.org/wiki/File:NASA-Mars2020Rover-FirstTestDrive-20191217.webm";

/// Altura que se descarga (480p). El vídeo por defecto la ofrece; si no la
/// ofrece, la prueba falla.
const ALTURA_PEDIDA: u32 = 480;

/// Nombre de la carpeta del audio: parece una plantilla de yt-dlp y debe
/// quedar tal cual.
const CARPETA_CON_ASPECTO_DE_PLANTILLA: &str = "audio %(id)s 100%";

/// Programas que lanza una descarga.
const PROGRAMAS_DE_LA_DESCARGA: [&str; 4] = ["yt-dlp", "ffmpeg", "ffprobe", "deno"];

/// Espera máxima a que desaparezcan los procesos detenidos.
const ESPERA_PROCESOS: std::time::Duration = std::time::Duration::from_secs(10);

/// Extensión exigida a todo vídeo descargado: mkv, sin alternativas
/// (orden del autor del 2026-12-07; `celtdv::argumentos::CONTENEDOR_VIDEO`).
const EXTENSION_VIDEO: &str = "mkv";

/// Marca EBML con la que empieza todo archivo Matroska (RFC 8794, apartado
/// 11.2.1, «EBML Element»: ID 0x1A45DFA3;
/// https://www.rfc-editor.org/rfc/rfc8794.html).
const MARCA_EBML: [u8; 4] = [0x1A, 0x45, 0xDF, 0xA3];

/// Elemento DocType de la cabecera EBML (ID 0x4282, RFC 8794, apartado
/// 11.2.6) con tamaño de 8 octetos (0x88) y el valor «matroska», que exige
/// a un mkv el RFC 9559, apartado 4.3
/// (https://www.rfc-editor.org/rfc/rfc9559.html). Distingue un mkv de un
/// webm, cuyo DocType es «webm»
/// (https://www.webmproject.org/docs/container/).
const DOCTYPE_MATROSKA: [u8; 11] = [
    0x42, 0x82, 0x88, b'm', b'a', b't', b'r', b'o', b's', b'k', b'a',
];

/// Octetos del principio del archivo en los que se busca la cabecera EBML,
/// que es lo primero del archivo y ocupa unas decenas de octetos.
const OCTETOS_DE_CABECERA: usize = 64;

/// Opciones de yt-dlp para que la descarga dure lo que el vídeo (59,6 s) y
/// la haga un ffmpeg hijo: `-re` hace que ffmpeg lea a la velocidad de
/// reproducción (https://ffmpeg.org/ffmpeg.html, opción `-re`).
const DESCARGA_LENTA_CON_FFMPEG: [&str; 4] = [
    "--downloader",
    "ffmpeg",
    "--downloader-args",
    "ffmpeg_i:-re",
];

/// Espera máxima a que aparezca el ffmpeg de la descarga.
const ESPERA_FFMPEG: std::time::Duration = std::time::Duration::from_secs(120);

/// Espera máxima a que la descarga detenida devuelva el control.
const ESPERA_FIN_TRAS_DETENER: std::time::Duration = std::time::Duration::from_secs(30);

fn url_de_prueba() -> String {
    std::env::var("CELTDV_URL_PRUEBA").unwrap_or_else(|_| URL_POR_DEFECTO.to_string())
}

fn imprimir() -> ReceptorLineas {
    Arc::new(|linea: LineaSalida| match linea {
        LineaSalida::Normal(t) => println!("    {t}"),
        LineaSalida::Aviso(t) => println!("    [!] {t}"),
    })
}

fn archivos_con_extension(carpeta: &Path, extensiones: &[&str]) -> Vec<PathBuf> {
    fs::read_dir(carpeta)
        .expect("leer carpeta de destino")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(OsStr::to_str)
                .is_some_and(|x| extensiones.contains(&x))
        })
        .collect()
}

/// Todo lo que hay en una carpeta.
fn contenido(carpeta: &Path) -> Vec<PathBuf> {
    fs::read_dir(carpeta)
        .expect("leer carpeta")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect()
}

/// Comprueba que en `carpeta` solo queda un vídeo, sin restos, y que es la
/// ruta final anotada. Devuelve ese vídeo.
/// Nombre del archivo, como texto.
fn nombre(archivo: &Path) -> String {
    archivo
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn unico_video_sin_restos(carpeta: &Path, finales: &[PathBuf]) -> PathBuf {
    let todo = contenido(carpeta);
    assert_eq!(todo.len(), 1, "debe quedar solo el vídeo final: {todo:?}");
    let video = todo[0].clone();
    let extension = video.extension().and_then(OsStr::to_str).unwrap_or("");
    assert_eq!(
        extension, EXTENSION_VIDEO,
        "el vídeo sale en mkv: {video:?}"
    );
    assert!(
        es_matroska(&video),
        "la cabecera no es la de un mkv: {video:?}"
    );
    assert_eq!(
        finales,
        std::slice::from_ref(&video),
        "la ruta final anotada es la del vídeo"
    );
    video
}

/// El archivo empieza por la cabecera EBML de un mkv: marca EBML y, en la
/// cabecera, el tipo de documento «matroska».
fn es_matroska(archivo: &Path) -> bool {
    let octetos = fs::read(archivo).expect("leer el vídeo");
    let cabecera = &octetos[..octetos.len().min(OCTETOS_DE_CABECERA)];
    cabecera.starts_with(&MARCA_EBML)
        && cabecera
            .windows(DOCTYPE_MATROSKA.len())
            .any(|trozo| trozo == DOCTYPE_MATROSKA)
}

fn altura_con_ffprobe(ffprobe: &Path, video: &Path) -> u32 {
    let salida = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=height",
            "-of",
            "csv=p=0",
        ])
        .arg(video)
        .output()
        .expect("ejecutar ffprobe");
    assert!(salida.status.success(), "ffprobe falló");
    String::from_utf8_lossy(&salida.stdout)
        .trim()
        .parse()
        .expect("altura numérica")
}

/// Códecs de las pistas del archivo, para dejar constancia en la salida.
fn codecs_con_ffprobe(ffprobe: &Path, archivo: &Path) -> Vec<String> {
    let salida = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
        ])
        .arg(archivo)
        .output()
        .expect("ejecutar ffprobe");
    assert!(salida.status.success(), "ffprobe falló");
    String::from_utf8_lossy(&salida.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .collect()
}

fn ffprobe(contexto: &Contexto) -> PathBuf {
    contexto.carpetas().binarios().join(if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    })
}

/// El nombre del vídeo exacto lleva su resolución y, si se pide otra vez,
/// yt-dlp dice que ya estaba descargado y da la ruta real del archivo.
fn comprobar_nombre_y_repeticion(
    contexto: &Contexto,
    video: &PeticionDescarga,
    elegida: Resolucion,
    descargado: &Path,
    control: &ControlProceso,
) {
    let resolucion_en_el_nombre = match elegida.fps {
        Some(fps) => format!(" [{}p{fps}].", elegida.alto),
        None => format!(" [{}p].", elegida.alto),
    };
    assert!(
        nombre(descargado).contains(&resolucion_en_el_nombre),
        "el nombre lleva {resolucion_en_el_nombre}: {descargado:?}"
    );
    // La interfaz anota cada descarga en el historial, y con él se sabe que
    // el archivo que ya está salió de esta misma dirección.
    anotar_como_la_interfaz(contexto, video, descargado);
    println!("Pidiendo otra vez la misma resolución en la misma carpeta");
    let repetida = contexto
        .descargar(video, imprimir(), control)
        .expect("descarga repetida");
    assert!(repetida.ya_existia, "yt-dlp dice que ya estaba descargado");
    assert_eq!(
        repetida.archivos,
        vec![descargado.to_path_buf()],
        "con su ruta real"
    );
}

/// Anota la descarga en el historial como lo hace la interfaz al terminar.
fn anotar_como_la_interfaz(contexto: &Contexto, video: &PeticionDescarga, descargado: &Path) {
    contexto
        .anotar_historial(EntradaHistorial {
            fecha: 0,
            titulo: nombre(descargado),
            url: video.url.como_texto().to_string(),
            formato: FormatoAnotado::Pedido(video.formato),
            carpeta: video.carpeta_destino.ruta().to_path_buf(),
            archivos: vec![descargado.to_path_buf()],
            resultado: ResultadoDescarga::Completada,
        })
        .expect("anotar en el historial");
}

#[test]
#[ignore = "necesita red: instala dependencias y descarga un vídeo"]
fn instala_portable_y_descarga_audio_y_la_resolucion_elegida() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let ejecutable = temporal.path().join("celtdv");
    let contexto = Contexto::desde_ejecutable(&ejecutable).expect("contexto portable");
    assert!(temporal.path().join("celtdv.toml").is_file());
    assert!(contexto.faltan_componentes());

    println!("Instalando componentes en {}", temporal.path().display());
    let resultados = contexto
        .comprobar_actualizaciones(
            celtdv::instalador::ModoDeComprobacion::Automatica,
            &mut |e| println!("  {}", celtdv::textos::describir_evento(&e)),
        )
        .expect("instalación con huellas oficiales verificadas");
    for (componente, resultado) in &resultados {
        println!(
            "  {}",
            celtdv::textos::describir_comprobacion(*componente, resultado)
        );
    }
    assert!(!contexto.faltan_componentes());
    let plataforma = contexto.plataforma();
    for componente in Componente::TODOS {
        let binario = contexto.carpetas().binario(plataforma, componente);
        assert!(binario.starts_with(temporal.path()));
    }
    // Una segunda comprobación dentro del intervalo no consulta nada.
    let segunda = contexto
        .comprobar_actualizaciones(
            celtdv::instalador::ModoDeComprobacion::Automatica,
            &mut |_| {},
        )
        .expect("segunda comprobación");
    assert!(segunda
        .iter()
        .all(|(_, r)| matches!(r, ResultadoComprobacion::NoTocaba)));

    let destino = temporal.path().join("salida");
    fs::create_dir_all(&destino).expect("carpeta de salida");
    let url = UrlVideo::nueva(&url_de_prueba()).expect("URL válida");
    let control = ControlProceso::nuevo();

    println!("Descargando audio mp3 de {}", url.como_texto());
    let carpeta_audio = destino.join(CARPETA_CON_ASPECTO_DE_PLANTILLA);
    fs::create_dir_all(&carpeta_audio).expect("carpeta del audio");
    let audio = PeticionDescarga {
        url: url.clone(),
        carpeta_destino: CarpetaDestino::desde_ruta(&carpeta_audio).expect("carpeta válida"),
        formato: Formato::Audio,
    };
    let finales = contexto
        .descargar(&audio, imprimir(), &control)
        .expect("descarga de audio");
    let mp3 = archivos_con_extension(&carpeta_audio, &["mp3"]);
    assert_eq!(mp3.len(), 1, "debe quedar un mp3");
    assert_eq!(finales.archivos, mp3, "la ruta final anotada es la del mp3");
    assert!(!finales.ya_existia, "el mp3 se acaba de descargar");

    println!("Consultando las resoluciones reales");
    let InfoConsulta::Video { resoluciones, .. } = contexto
        .consultar(&url, &celtdv::proceso::ControlProceso::nuevo())
        .expect("consulta")
    else {
        panic!("debería ser un vídeo");
    };
    println!("  {resoluciones:?}");
    let Some(elegida) = resoluciones
        .iter()
        .find(|r| r.alto == ALTURA_PEDIDA)
        .copied()
    else {
        panic!("el vídeo no ofrece {ALTURA_PEDIDA}p: {resoluciones:?}");
    };

    println!("Descargando la resolución {}p", elegida.alto);
    let carpeta_video = destino.join("video");
    fs::create_dir_all(&carpeta_video).expect("carpeta del vídeo");
    let video = PeticionDescarga {
        url,
        carpeta_destino: CarpetaDestino::desde_ruta(&carpeta_video).expect("carpeta válida"),
        formato: Formato::Video(Calidad::Exacta(elegida)),
    };
    let finales = contexto
        .descargar(&video, imprimir(), &control)
        .expect("descarga de vídeo");
    assert!(!finales.ya_existia, "el vídeo se acaba de descargar");
    let descargado = unico_video_sin_restos(&carpeta_video, &finales.archivos);
    let altura = altura_con_ffprobe(&ffprobe(&contexto), &descargado);
    println!("Altura del vídeo descargado: {altura} ({descargado:?})");
    assert_eq!(altura, ALTURA_PEDIDA, "la altura es la pedida");
    comprobar_nombre_y_repeticion(&contexto, &video, elegida, &descargado, &control);

    println!("Descargando «Mejor disponible» completa");
    let carpeta_mejor = destino.join("mejor");
    fs::create_dir_all(&carpeta_mejor).expect("carpeta de la mejor");
    let mejor = PeticionDescarga {
        url: video.url,
        carpeta_destino: CarpetaDestino::desde_ruta(&carpeta_mejor).expect("carpeta válida"),
        formato: Formato::Video(Calidad::Mejor),
    };
    let finales = contexto
        .descargar(&mejor, imprimir(), &control)
        .expect("descarga de la mejor calidad");
    let descargado = unico_video_sin_restos(&carpeta_mejor, &finales.archivos);
    let altura = altura_con_ffprobe(&ffprobe(&contexto), &descargado);
    let mayor = resoluciones.iter().map(|r| r.alto).max().unwrap_or(0);
    println!(
        "Mejor disponible: {altura} líneas, códecs {:?} ({descargado:?}); la mayor ofrecida, {mayor}",
        codecs_con_ffprobe(&ffprobe(&contexto), &descargado)
    );
    assert_eq!(altura, mayor, "«Mejor» descarga la mayor resolución");
    assert!(
        nombre(&descargado).contains(&format!(" [{mayor}p")),
        "el nombre lleva la resolución que se descargó: {descargado:?}"
    );
    println!("FIN prueba de integración: correcta");
}

#[test]
#[ignore = "necesita red: instala dependencias y detiene una descarga"]
fn detener_cancela_y_borra_los_parciales() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let contexto =
        Arc::new(Contexto::desde_ejecutable(&temporal.path().join("celtdv")).expect("contexto"));
    contexto
        .comprobar_actualizaciones(
            celtdv::instalador::ModoDeComprobacion::Automatica,
            &mut |_| {},
        )
        .expect("instalación");
    let destino = temporal.path().join("salida");
    fs::create_dir_all(&destino).expect("carpeta de salida");
    let control = ControlProceso::nuevo();
    let peticion = PeticionDescarga {
        url: UrlVideo::nueva(&url_de_prueba()).expect("URL válida"),
        carpeta_destino: CarpetaDestino::desde_ruta(&destino).expect("carpeta válida"),
        formato: Formato::Video(Calidad::Mejor),
    };
    let opciones: Vec<OsString> = DESCARGA_LENTA_CON_FFMPEG
        .iter()
        .map(OsString::from)
        .collect();
    let (avisar_fin, fin) = std::sync::mpsc::channel();
    {
        let contexto = Arc::clone(&contexto);
        let control = Arc::clone(&control);
        std::thread::spawn(move || {
            let resultado =
                contexto.descargar_con_opciones(&peticion, &opciones, imprimir(), &control);
            let _ = avisar_fin.send(resultado);
        });
    }

    // Se espera a tener un ffmpeg hijo vivo; la descarga no puede haber
    // terminado, porque dura lo que el vídeo.
    let limite = std::time::Instant::now() + ESPERA_FFMPEG;
    let lanzados = loop {
        let lanzados = procesos_de_la_descarga();
        if lanzados.iter().any(|p| p.nombre == "ffmpeg") {
            break lanzados;
        }
        if let Ok(resultado) = fin.try_recv() {
            panic!("la descarga terminó antes de detenerla: {resultado:?}");
        }
        assert!(
            std::time::Instant::now() < limite,
            "no apareció ningún ffmpeg de la descarga: {lanzados:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(250));
    };
    println!("Procesos lanzados por la prueba: {lanzados:?}");
    assert!(
        lanzados.iter().any(|p| p.nombre == "yt-dlp"),
        "yt-dlp debería estar en el árbol de la prueba: {lanzados:?}"
    );
    control.detener().expect("detener");

    // Primero los procesos, sin esperar al hilo: si un hijo sobrevive, el
    // hilo puede no volver hasta que ese hijo termine.
    let vivos = siguen_vivos(&lanzados);
    assert!(
        vivos.is_empty(),
        "no debe quedar ningún proceso de la descarga: {vivos:?}"
    );
    let resultado = fin
        .recv_timeout(ESPERA_FIN_TRAS_DETENER)
        .expect("la descarga detenida devuelve el control");
    assert!(
        matches!(resultado, Err(celtdv::errores::Error::Cancelada)),
        "{resultado:?}"
    );
    let restos = contenido(&destino);
    assert!(
        restos.is_empty(),
        "no deben quedar archivos a medias: {restos:?}"
    );
    println!("FIN prueba de detener: correcta");
}

/// Un proceso del sistema.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Proceso {
    pid: u32,
    padre: u32,
    /// Nombre sin `.exe` y en minúsculas.
    nombre: String,
}

/// Procesos de yt-dlp, ffmpeg o deno que descienden de esta prueba (solo
/// su propio árbol, no los de todo el sistema).
fn procesos_de_la_descarga() -> Vec<Proceso> {
    let todos = procesos_del_sistema();
    let mut arbol = vec![std::process::id()];
    let mut i = 0;
    while i < arbol.len() {
        let padre = arbol[i];
        arbol.extend(
            todos
                .iter()
                .filter(|p| p.padre == padre && p.pid != padre)
                .map(|p| p.pid),
        );
        i += 1;
    }
    todos
        .into_iter()
        .filter(|p| arbol[1..].contains(&p.pid))
        .filter(|p| PROGRAMAS_DE_LA_DESCARGA.contains(&p.nombre.as_str()))
        .collect()
}

/// De los procesos dados, los que siguen vivos (mismo PID y mismo nombre)
/// tras esperar como mucho [`ESPERA_PROCESOS`].
fn siguen_vivos(lanzados: &[Proceso]) -> Vec<Proceso> {
    let limite = std::time::Instant::now() + ESPERA_PROCESOS;
    loop {
        let todos = procesos_del_sistema();
        let vivos: Vec<Proceso> = lanzados
            .iter()
            .filter(|l| todos.iter().any(|p| p.pid == l.pid && p.nombre == l.nombre))
            .cloned()
            .collect();
        if vivos.is_empty() || std::time::Instant::now() >= limite {
            return vivos;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

fn normalizar(nombre: &str) -> String {
    let nombre = nombre.trim().to_lowercase();
    nombre.strip_suffix(".exe").unwrap_or(&nombre).to_string()
}

#[cfg(target_os = "linux")]
fn procesos_del_sistema() -> Vec<Proceso> {
    fs::read_dir("/proc")
        .expect("leer /proc")
        .filter_map(Result::ok)
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            let stat = fs::read_to_string(e.path().join("stat")).ok()?;
            // «pid (nombre) estado padre …»; el nombre puede llevar espacios.
            let abre = stat.find('(')?;
            let cierra = stat.rfind(')')?;
            let nombre = normalizar(&stat[abre + 1..cierra]);
            let padre = stat[cierra + 1..].split_whitespace().nth(1)?.parse().ok()?;
            Some(Proceso { pid, padre, nombre })
        })
        .collect()
}

#[cfg(windows)]
fn procesos_del_sistema() -> Vec<Proceso> {
    let sistema = std::env::var_os("SystemRoot").expect("SystemRoot");
    let powershell = Path::new(&sistema)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let salida = Command::new(powershell)
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_Process | ForEach-Object { '{0} {1} {2}' -f $_.ProcessId, $_.ParentProcessId, $_.Name }",
        ])
        .output()
        .expect("listar procesos");
    String::from_utf8_lossy(&salida.stdout)
        .lines()
        .filter_map(|linea| {
            let mut partes = linea.splitn(3, ' ');
            let pid = partes.next()?.trim().parse().ok()?;
            let padre = partes.next()?.trim().parse().ok()?;
            let nombre = normalizar(partes.next()?);
            Some(Proceso { pid, padre, nombre })
        })
        .collect()
}
