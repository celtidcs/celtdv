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
