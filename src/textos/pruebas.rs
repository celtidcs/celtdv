//! Pruebas de `textos`.

use super::*;
use std::path::PathBuf;

#[test]
fn el_error_de_huella_dice_que_se_borro() {
    let texto = describir_error(&Error::HuellaNoCoincide {
        archivo: PathBuf::from("ffmpeg.descarga"),
        esperada: "a".into(),
        obtenida: "b".into(),
    });
    assert!(texto.contains("no coincide"));
    assert!(texto.contains("se ha borrado"));
}

#[test]
fn la_fecha_se_escribe_en_utc() {
    assert_eq!(fecha(0), "1970-01-01 00:00 UTC");
    assert_eq!(fecha(1_796_515_200 + 37_800), "2026-12-06 10:30 UTC");
    assert_eq!(fecha(951_782_400), "2000-02-29 00:00 UTC");
}

#[test]
fn las_resoluciones_se_describen_con_sus_fps() {
    let r = Resolucion {
        alto: 1080,
        fps: Some(60),
    };
    assert_eq!(describir_resolucion(&r), "1080p 60 fps");
    assert_eq!(
        describir_resolucion(&Resolucion {
            alto: 1440,
            fps: None
        }),
        "1440p"
    );
}

#[test]
fn los_avisos_llevan_prefijo() {
    assert_eq!(describir_linea(&LineaSalida::Aviso("x".into())), "[!] x");
}

#[test]
fn el_progreso_de_varios_videos_dice_cual_va() {
    assert_eq!(progreso_descarga(2, 5), "En curso… 2 / 5");
}

#[test]
fn la_linea_del_historial_junta_fecha_titulo_formato_y_resultado() {
    let entrada = EntradaHistorial {
        fecha: 0,
        titulo: "Título".into(),
        url: "https://ejemplo.org/v".into(),
        formato: "Vídeo, 720p".into(),
        carpeta: PathBuf::from("salida"),
        archivos: Vec::new(),
        resultado: ResultadoDescarga::Cancelada,
    };
    assert_eq!(
        linea_historial(&entrada),
        "1970-01-01 00:00 UTC · Título · Vídeo, 720p · Cancelada"
    );
}

#[test]
fn los_detalles_de_historial_y_de_inspeccion_se_componen_aqui() {
    assert_eq!(
        version_de_historial_desconocida(9),
        "versión de formato 9 desconocida"
    );
    assert_eq!(
        formato_de_inspeccion_no_valido("video", "audio", Some("gif")),
        "formato debe ser «video» o «audio», no Some(\"gif\")"
    );
    let error = std::io::Error::other("cerrada");
    assert_eq!(
        fallo_de_la_inspeccion(&error),
        "fallo de entrada o salida en la inspección: cerrada"
    );
}

#[test]
fn la_opcion_de_video_anuncia_mkv() {
    assert_eq!(OPCION_VIDEO, "Vídeo (mkv)");
}

#[test]
fn la_ruta_extendida_de_windows_se_muestra_como_la_escribe_el_usuario() {
    // La letra de unidad va aparte para que el texto no parezca la ruta
    // de un equipo concreto.
    let unidad = "D";
    assert_eq!(
        ruta_legible(Path::new(&format!(
            r"\\?\{unidad}:\datos\celtdv\yt-dlp.exe"
        ))),
        format!(r"{unidad}:\datos\celtdv\yt-dlp.exe")
    );
    assert_eq!(
        ruta_legible(Path::new(r"\\?\UNC\servidor\carpeta")),
        r"\\servidor\carpeta"
    );
    assert_eq!(ruta_legible(Path::new("datos/bin")), "datos/bin");
}

#[test]
fn el_fallo_de_yt_dlp_dice_el_programa_y_la_causa_sin_la_ruta() {
    let programa = Path::new("celtdv-datos").join("bin").join("yt-dlp.exe");
    let texto = describir_error(&Error::ProcesoFallido {
        programa,
        codigo: Some(1),
        ultimo_error: Some("ERROR: [generic] Unable to download webpage".into()),
    });
    assert!(
        texto.starts_with("yt-dlp.exe terminó con el código 1"),
        "{texto}"
    );
    assert!(texto.contains("Unable to download webpage"), "{texto}");
    assert!(!texto.contains("celtdv-datos"), "{texto}");
}

#[test]
fn el_fallo_sin_causa_lo_dice() {
    let texto = describir_error(&Error::ProcesoFallido {
        programa: PathBuf::from("yt-dlp"),
        codigo: Some(2),
        ultimo_error: None,
    });
    assert_eq!(texto, "yt-dlp terminó con el código 2, sin decir la causa");
}

#[test]
fn un_programa_que_no_existe_se_explica_en_espanol() {
    let texto = describir_error(&Error::LanzarProceso {
        programa: PathBuf::from("xdg-open"),
        origen: std::io::Error::from(std::io::ErrorKind::NotFound),
    });
    assert_eq!(
        texto,
        format!("No se pudo ejecutar xdg-open: {NO_SE_ENCUENTRA_EL_PROGRAMA}")
    );
}

#[test]
fn el_texto_de_version_distinta_dice_la_obtenida_la_pedida_y_que_no_se_instala() {
    let programa = Path::new("celtdv-datos").join("bin").join("yt-dlp.nuevo");
    let texto = describir_error(&Error::VersionDistinta {
        programa,
        esperada: "2026.12.06".into(),
        obtenida: "2026.11.30".into(),
    });
    assert_eq!(
        texto,
        "yt-dlp.nuevo dice ser la versión «2026.11.30» y se pidió la «2026.12.06»; no se instala"
    );
}

#[test]
fn los_avisos_de_utf8_de_la_configuracion_se_dicen_en_espanol_y_nombran_la_clave() {
    let archivo = describir_aviso_de_configuracion(&AvisoDeConfiguracion {
        clave: String::new(),
        tipo: TipoDeAviso::NoEsUtf8,
    });
    assert!(
        archivo.starts_with("celtdv.toml no está guardado en UTF-8: se ha leído cambiando por"),
        "{archivo}"
    );
    assert!(archivo.contains("toman su valor por defecto"), "{archivo}");
    assert!(archivo.contains("el archivo no se toca"), "{archivo}");
    let clave = describir_aviso_de_configuracion(&AvisoDeConfiguracion {
        clave: "general.carpeta_destino_inicial".into(),
        tipo: TipoDeAviso::ValorIlegible,
    });
    assert_eq!(
        clave,
        "celtdv.toml: el valor de «general.carpeta_destino_inicial» tiene caracteres que no están en UTF-8; se usa su valor por defecto"
    );
}
