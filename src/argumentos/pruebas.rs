//! Pruebas de `argumentos`.

use super::*;
use crate::carpeta_destino::CarpetaDestino;

fn herramientas() -> RutasHerramientas {
    let base = std::env::temp_dir().join("portable").join("datos");
    RutasHerramientas {
        carpeta_ffmpeg: base.join("bin"),
        deno: base.join("bin").join("deno"),
        cache_ytdlp: base.join("cache"),
        archivo_rutas_finales: base.join("tmp").join("rutas.txt"),
    }
}

fn peticion(formato: Formato) -> PeticionDescarga {
    let Ok(url) = UrlVideo::nueva(" https://www.youtube.com/watch?v=abc ") else {
        panic!("URL válida");
    };
    PeticionDescarga {
        url,
        carpeta_destino: CarpetaDestino::sin_comprobar(std::env::temp_dir().join("Mis vídeos")),
        formato,
    }
}

fn posicion(args: &[OsString], valor: &str) -> Option<usize> {
    args.iter().position(|a| a == valor)
}

fn valor_tras(args: &[OsString], opcion: &str) -> Option<OsString> {
    posicion(args, opcion).and_then(|i| args.get(i + 1).cloned())
}

#[test]
fn audio_pide_mp3_de_maxima_calidad() {
    let args = construir(&peticion(Formato::Audio), &herramientas());
    assert!(posicion(&args, "-x").is_some());
    assert_eq!(valor_tras(&args, "--audio-format"), Some("mp3".into()));
    assert_eq!(valor_tras(&args, "--audio-quality"), Some("0".into()));
    assert!(posicion(&args, "-f").is_none());
}

#[test]
fn video_exacto_pide_esa_altura_y_fps_sin_recodificar() {
    let calidad = Calidad::Exacta(Resolucion {
        alto: 720,
        fps: Some(60),
    });
    let args = construir(&peticion(Formato::Video(calidad)), &herramientas());
    assert_eq!(
        valor_tras(&args, "-f"),
        Some("bv*[height=720][fps<=?60]+ba/b[height=720][fps<=?60]".into())
    );
    assert!(posicion(&args, "-S").is_none());
    assert_eq!(
        valor_tras(&args, "--merge-output-format"),
        Some("mkv".into())
    );
    assert_eq!(valor_tras(&args, "--remux-video"), Some("mkv".into()));
    assert!(posicion(&args, "--recode-video").is_none());
    assert!(posicion(&args, "-x").is_none());
}

#[test]
fn mejor_no_se_limita_a_mp4() {
    let args = construir(&peticion(Formato::Video(Calidad::Mejor)), &herramientas());
    assert_eq!(valor_tras(&args, "-f"), Some("bv*+ba/b".into()));
    assert!(posicion(&args, "-S").is_none());
    assert!(!args.iter().any(|a| a.to_string_lossy().contains("ext:mp4")));
}

#[test]
fn exacta_sin_fps_solo_filtra_la_altura() {
    let calidad = Calidad::Exacta(Resolucion {
        alto: 480,
        fps: None,
    });
    assert_eq!(
        selector_de_video(calidad),
        "bv*[height=480]+ba/b[height=480]"
    );
}

#[test]
fn maxima_ordena_por_resolucion_limite() {
    let args = construir(
        &peticion(Formato::Video(Calidad::Maxima(1080))),
        &herramientas(),
    );
    assert_eq!(valor_tras(&args, "-f"), Some("bv*+ba/b".into()));
    assert_eq!(valor_tras(&args, "-S"), Some("res:1080".into()));
}

#[test]
fn la_descarga_anota_la_ruta_final_y_no_sigue_listas() {
    let h = herramientas();
    let args = construir(&peticion(Formato::Audio), &h);
    assert!(posicion(&args, "--no-playlist").is_some());
    let i = posicion(&args, "--print-to-file");
    assert_eq!(
        i.and_then(|i| args.get(i + 1).cloned()),
        Some("after_move:filepath".into())
    );
    assert_eq!(
        i.and_then(|i| args.get(i + 2).cloned()),
        Some(h.archivo_rutas_finales.into_os_string())
    );
}

#[test]
fn el_archivo_de_rutas_finales_con_porcentaje_va_escapado() {
    let mut h = herramientas();
    h.archivo_rutas_finales = std::env::temp_dir().join("100% %(id)s").join("rutas.txt");
    let args = construir(&peticion(Formato::Audio), &h);
    let i = posicion(&args, "--print-to-file");
    let esperado = std::env::temp_dir()
        .join("100%% %%(id)s")
        .join("rutas.txt")
        .into_os_string();
    assert_eq!(i.and_then(|i| args.get(i + 2).cloned()), Some(esperado));
}

#[test]
fn la_consulta_pide_json_plano_sin_descargar() {
    let Ok(url) = UrlVideo::nueva("https://www.youtube.com/playlist?list=PL1") else {
        panic!("URL válida");
    };
    let args = construir_consulta(&url, &herramientas());
    assert!(posicion(&args, "--dump-single-json").is_some());
    assert!(posicion(&args, "--flat-playlist").is_some());
    assert!(posicion(&args, "--no-playlist").is_none());
    assert_eq!(
        args.last(),
        Some(&OsString::from("https://www.youtube.com/playlist?list=PL1"))
    );
}

#[test]
fn la_carpeta_va_en_p_y_la_plantilla_es_solo_el_nombre() {
    let p = peticion(Formato::Audio);
    let args = construir(&p, &herramientas());
    assert_eq!(
        valor_tras(&args, "-P"),
        Some(p.carpeta_destino.ruta().as_os_str().to_os_string())
    );
    assert_eq!(valor_tras(&args, "-o"), Some("%(title)s.%(ext)s".into()));
}

#[test]
fn una_carpeta_con_aspecto_de_plantilla_no_entra_en_la_plantilla() {
    let mut p = peticion(Formato::Audio);
    let rara = std::env::temp_dir().join("%(uploader)s");
    p.carpeta_destino = CarpetaDestino::sin_comprobar(rara.clone());
    let args = construir(&p, &herramientas());
    assert_eq!(valor_tras(&args, "-P"), Some(rara.into_os_string()));
    assert_eq!(valor_tras(&args, "-o"), Some("%(title)s.%(ext)s".into()));
    let con_uploader = args
        .iter()
        .filter(|a| a.to_string_lossy().contains("%(uploader)s"))
        .count();
    assert_eq!(con_uploader, 1, "solo en -P, que no es plantilla");
}

#[test]
fn la_url_va_al_final_tras_doble_guion() {
    let args = construir(&peticion(Formato::Audio), &herramientas());
    let n = args.len();
    assert_eq!(args[n - 2], "--");
    assert_eq!(args[n - 1], "https://www.youtube.com/watch?v=abc");
}

#[test]
fn usa_las_herramientas_portables_y_no_la_configuracion_del_usuario() {
    let h = herramientas();
    let args = construir(&peticion(Formato::Audio), &h);
    assert!(posicion(&args, "--ignore-config").is_some());
    assert_eq!(
        valor_tras(&args, "--ffmpeg-location"),
        Some(h.carpeta_ffmpeg.clone().into_os_string())
    );
    assert_eq!(
        valor_tras(&args, "--cache-dir"),
        Some(h.cache_ytdlp.clone().into_os_string())
    );
    let mut motor = OsString::from("deno:");
    motor.push(h.deno.as_os_str());
    assert_eq!(valor_tras(&args, "--js-runtimes"), Some(motor));
    let i_no = posicion(&args, "--no-js-runtimes");
    let i_si = posicion(&args, "--js-runtimes");
    assert!(i_no < i_si, "--no-js-runtimes debe ir antes");
}

#[test]
fn url_no_valida_se_rechaza() {
    for mala in [
        "",
        "   ",
        "-o /etc/passwd",
        "ftp://x",
        "https://a b",
        "https://",
    ] {
        assert!(UrlVideo::nueva(mala).is_err(), "debería rechazar {mala:?}");
    }
    assert!(UrlVideo::nueva("http://ejemplo.org/v").is_ok());
}

/// Copia de `resolve_mapping` de yt-dlp (yt_dlp/postprocessor/ffmpeg.py,
/// https://github.com/yt-dlp/yt-dlp/blob/master/yt_dlp/postprocessor/ffmpeg.py):
/// el contenedor final de un archivo según las reglas de `--remux-video`.
fn contenedor_tras_remezcla(reglas: &str, origen: &str) -> Option<String> {
    reglas
        .to_lowercase()
        .split('/')
        .find_map(|regla| match regla.split_once('>') {
            None => Some(regla.trim().to_string()),
            Some((de, a)) if de.trim() == origen => Some(a.trim().to_string()),
            Some(_) => None,
        })
}

#[test]
fn todo_video_sale_en_mkv_sin_recodificar() {
    // Orden del autor del 2026-12-07: el vídeo sale siempre en mkv. Se
    // mezcle o no, cualquier contenedor de origen acaba en mkv, nunca en
    // mp4 ni en webm, y nunca se recodifica. Antes «Mejor» elegía el webm
    // original (VP8) y `--remux-video mp4` dejaba un mp4 roto.
    for calidad in [
        Calidad::Mejor,
        Calidad::Maxima(720),
        Calidad::Exacta(Resolucion {
            alto: 1080,
            fps: None,
        }),
    ] {
        let args = construir(&peticion(Formato::Video(calidad)), &herramientas());
        let Some(reglas) = valor_tras(&args, "--remux-video") else {
            panic!("falta --remux-video");
        };
        let reglas = reglas.to_string_lossy().into_owned();
        for origen in ["webm", "mp4", "mkv", "flv", "mov", "3gp", "avi"] {
            assert_eq!(
                contenedor_tras_remezcla(&reglas, origen).as_deref(),
                Some("mkv"),
                "{origen}"
            );
        }
        assert_eq!(
            valor_tras(&args, "--merge-output-format"),
            Some("mkv".into())
        );
        assert!(posicion(&args, "--recode-video").is_none());
    }
}

#[test]
fn las_opciones_extra_van_antes_de_la_url() {
    let extra: Vec<OsString> = vec!["--limit-rate".into(), "50K".into()];
    let args = construir_con_opciones(
        &peticion(Formato::Video(Calidad::Mejor)),
        &herramientas(),
        &extra,
    );
    let n = args.len();
    assert_eq!(args[n - 4..n - 2], extra[..]);
    assert_eq!(args[n - 2], "--");
    assert_eq!(args[n - 1], "https://www.youtube.com/watch?v=abc");
    // Sin opciones extra, igual que `construir`.
    assert_eq!(
        construir_con_opciones(&peticion(Formato::Audio), &herramientas(), &[]),
        construir(&peticion(Formato::Audio), &herramientas())
    );
}

#[test]
fn el_aviso_de_print_to_file_es_una_linea_interna() {
    let h = herramientas();
    let linea = format!(
        "[info] Writing '%(filepath)s' to: {}\n",
        h.archivo_rutas_finales.display()
    );
    assert!(es_linea_interna(&linea, &h.archivo_rutas_finales));
}

#[test]
fn las_demas_lineas_no_son_internas() {
    let h = herramientas();
    for linea in [
        "[download] 100% of 7.39MiB in 00:00:01",
        "[info] Writing video subtitles to: video.es.vtt",
        "[info] Writing '%(filepath)s' to: otro-archivo.txt",
        "[download] Destination: rutas.txt",
    ] {
        assert!(
            !es_linea_interna(linea, &h.archivo_rutas_finales),
            "{linea}"
        );
    }
}

fn exacta(alto: u32, fps: Option<u32>) -> Formato {
    Formato::Video(Calidad::Exacta(Resolucion { alto, fps }))
}

#[test]
fn el_video_exacto_lleva_su_resolucion_en_el_nombre() {
    let args = construir(&peticion(exacta(1080, Some(60))), &herramientas());
    assert_eq!(
        valor_tras(&args, "-o"),
        Some("%(title)s [1080p60].%(ext)s".into())
    );
    assert_eq!(
        plantilla_nombre_salida(exacta(1080, None)),
        "%(title)s [1080p].%(ext)s"
    );
}

#[test]
fn dos_resoluciones_del_mismo_video_dan_dos_nombres() {
    let opciones = [
        exacta(2160, Some(60)),
        exacta(1080, Some(60)),
        exacta(1080, Some(30)),
        exacta(1080, None),
        exacta(360, Some(30)),
    ];
    let nombres: std::collections::BTreeSet<String> = opciones
        .iter()
        .map(|f| plantilla_nombre_salida(*f))
        .collect();
    assert_eq!(nombres.len(), opciones.len(), "{nombres:?}");
}

#[test]
fn sin_resolucion_exacta_el_nombre_lleva_la_que_descarga_yt_dlp() {
    let esperado = "%(title)s [%(height&{}p|audio)s%(fps&{:.0f}|)s].%(ext)s";
    for calidad in [Calidad::Mejor, Calidad::Maxima(720)] {
        let args = construir(&peticion(Formato::Video(calidad)), &herramientas());
        assert_eq!(
            valor_tras(&args, "-o"),
            Some(esperado.into()),
            "{calidad:?}"
        );
    }
}

#[test]
fn el_audio_no_cambia_de_nombre() {
    assert_eq!(plantilla_nombre_salida(Formato::Audio), "%(title)s.%(ext)s");
}

/// C1: con el identificador, el nombre lleva `[%(id)s]` justo antes de la
/// extensión, en vídeo y en audio.
#[test]
fn la_plantilla_con_identificador_lo_pone_antes_de_la_extension() {
    assert_eq!(
        plantilla_de(Formato::Audio, NombreDeSalida::ConIdentificador),
        "%(title)s [%(id)s].%(ext)s"
    );
    assert_eq!(
        plantilla_de(exacta(1080, None), NombreDeSalida::ConIdentificador),
        "%(title)s [1080p] [%(id)s].%(ext)s"
    );
    assert_eq!(
        plantilla_de(Formato::Audio, NombreDeSalida::Titulo),
        plantilla_nombre_salida(Formato::Audio)
    );
}

/// Un avi sin marcas de tiempo (archive.org BigBuckBunny_328, DivX) no se
/// podía pasar a mkv: ffmpeg decía «Can't write packet with unknown
/// timestamp». El cambio de contenedor genera las marcas que faltan.
#[test]
fn el_cambio_a_mkv_genera_las_marcas_de_tiempo_que_faltan() {
    let args = construir(&peticion(Formato::Video(Calidad::Mejor)), &herramientas());
    assert_eq!(
        valor_tras(&args, "--postprocessor-args"),
        Some("VideoRemuxer+ffmpeg_i:-fflags +genpts".into())
    );
    let audio = construir(&peticion(Formato::Audio), &herramientas());
    assert!(posicion(&audio, "--postprocessor-args").is_none());
}
