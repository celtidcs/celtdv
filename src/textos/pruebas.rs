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
        formato: crate::historial::FormatoAnotado::DescritoEnVersion1("Vídeo, 720p".into()),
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
fn lo_ya_descargado_se_dice_en_espanol_y_no_como_completado() {
    assert_eq!(ESTADO_YA_DESCARGADO, "Ya estaba descargado");
    assert_eq!(
        describir_resultado(&ResultadoDescarga::YaDescargada),
        ESTADO_YA_DESCARGADO
    );
    assert_ne!(ESTADO_YA_DESCARGADO, ESTADO_COMPLETADO);
    assert!(DESCARGA_YA_EXISTIA.starts_with(ESTADO_YA_DESCARGADO));
}

#[test]
fn los_detalles_de_historial_y_de_inspeccion_se_componen_aqui() {
    assert_eq!(
        version_de_historial_desconocida(9),
        "versión de formato 9 desconocida"
    );
    assert_eq!(
        formato_de_inspeccion_no_valido("video", "audio", Some("gif")),
        "formato debe ser «video» o «audio», no «gif»"
    );
    assert_eq!(
        formato_de_inspeccion_no_valido("video", "audio", None),
        "formato debe ser «video» o «audio», no ninguno"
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

/// C2: un error de yt-dlp que no se reconoce se explica en español, con el
/// texto original debajo como detalle técnico.
#[test]
fn un_error_no_reconocido_se_explica_en_espanol_con_el_detalle_debajo() {
    let texto = describir_error(&Error::ProcesoFallido {
        programa: PathBuf::from("yt-dlp"),
        codigo: Some(1),
        ultimo_error: Some("ERROR: [generic] Unable to download webpage".into()),
    });
    let (primera, detalle) = texto.split_once('\n').expect("explicación y detalle");
    assert!(primera.contains("no reconoce"), "{texto}");
    assert!(!primera.contains("Unable"), "{texto}");
    assert_eq!(
        detalle,
        format!("{DETALLE_TECNICO}ERROR: [generic] Unable to download webpage.")
    );
}

#[test]
fn un_error_conocido_de_yt_dlp_se_explica_solo_en_espanol() {
    let texto = describir_error(&Error::ProcesoFallido {
        programa: PathBuf::from("yt-dlp"),
        codigo: Some(1),
        ultimo_error: Some(
            "ERROR: [instagram:story] You need to log in to access this content. Use --cookies-from-browser or --cookies for the authentication.".into(),
        ),
    });
    // C2: la explicación en español va primero y sola en su línea; el texto
    // de yt-dlp queda debajo como detalle técnico.
    let (primera, detalle) = texto.split_once('\n').expect("explicación y detalle");
    assert_eq!(primera, explicar_causa(CausaConocida::ExigeSesion));
    assert!(primera.contains("CeltDV no inicia sesión"), "{texto}");
    assert!(primera.contains("iniciar sesión"), "{texto}");
    assert!(
        !primera.contains("log in"),
        "sin el texto en inglés: {texto}"
    );
    assert!(detalle.starts_with(DETALLE_TECNICO), "{texto}");
    assert!(detalle.contains("You need to log in"), "{texto}");
    let no_admitido = describir_error(&Error::ProcesoFallido {
        programa: PathBuf::from("yt-dlp"),
        codigo: Some(1),
        ultimo_error: Some("ERROR: Unsupported URL: https://www.wikipedia.org/".into()),
    });
    assert!(no_admitido.contains("supportedsites.md"), "{no_admitido}");
}

#[test]
fn cada_causa_conocida_tiene_su_explicacion() {
    let causas = [
        CausaConocida::ProtegidoConDrm,
        CausaConocida::ExigeSesion,
        CausaConocida::BloqueadoEnElPais,
        CausaConocida::SitioNoAdmitido,
        CausaConocida::NoDisponible,
        CausaConocida::Rechazada,
        CausaConocida::SinConexion,
        CausaConocida::Privado,
        CausaConocida::RestringidoPorEdad,
        CausaConocida::DirectoNoDisponible,
        CausaConocida::TiempoAgotado,
    ];
    let textos: std::collections::BTreeSet<String> =
        causas.iter().map(|c| explicar_causa(*c)).collect();
    assert_eq!(textos.len(), causas.len());
    assert!(textos.iter().all(|t| t.ends_with('.')));
}

#[test]
fn los_estados_de_la_descarga_concuerdan_en_femenino() {
    assert_eq!(ESTADO_COMPLETADO, "Completada");
    assert_eq!(ESTADO_CANCELADA, "Cancelada");
}

#[test]
fn el_fallo_sin_causa_lo_dice() {
    let texto = describir_error(&Error::ProcesoFallido {
        programa: PathBuf::from("yt-dlp"),
        codigo: Some(2),
        ultimo_error: None,
    });
    assert_eq!(texto, "yt-dlp terminó con el código 2, sin decir la causa.");
}

#[test]
fn un_programa_que_no_existe_se_explica_en_espanol() {
    let texto = describir_error(&Error::LanzarProceso {
        programa: PathBuf::from("xdg-open"),
        origen: std::io::Error::from(std::io::ErrorKind::NotFound),
    });
    assert_eq!(
        texto,
        format!("No se pudo ejecutar xdg-open: {NO_SE_ENCUENTRA_EL_PROGRAMA}.")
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
        "yt-dlp.nuevo dice ser la versión «2026.11.30» y se pidió la «2026.12.06»; no se instala."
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
        "celtdv.toml: el valor de «general.carpeta_destino_inicial» tiene caracteres que no están en UTF-8; se usa su valor por defecto."
    );
}

#[test]
fn el_valor_no_valido_se_muestra_tal_cual_y_no_como_en_rust() {
    let texto = describir_error(&Error::ValorNoValido {
        campo: "carpeta".into(),
        valor: r"datos\bin".into(),
        motivo: MotivoInvalidez::NombreCarpetaNoSimple,
    });
    assert!(texto.contains(r"(«datos\bin»)"), "{texto}");
    assert!(!texto.contains(r"\\"), "{texto}");
    let video = describir_error(&Error::ValorNoValido {
        campo: "url".into(),
        valor: "ftp://x".into(),
        motivo: MotivoInvalidez::UrlVideoMalFormada,
    });
    assert!(
        video.contains("la dirección del vídeo debe empezar"),
        "{video}"
    );
}

#[test]
fn los_mensajes_terminan_en_punto_una_sola_vez() {
    assert_eq!(con_punto_final("hola".into()), "hola.");
    assert_eq!(con_punto_final("hola.".into()), "hola.");
    assert_eq!(con_punto_final("¿hola?".into()), "¿hola?");
    assert_eq!(con_punto_final(String::new()), "");
    assert_eq!(
        describir_error(&Error::DescargaEnCurso),
        "Ya hay una descarga en curso."
    );
}

/// C13: una compilación nueva de la misma versión no dice «de X a X».
#[test]
fn una_compilacion_nueva_de_la_misma_version_no_dice_de_x_a_x() {
    let misma = crate::instalador::ResultadoComprobacion::Actualizado {
        anterior: Some("n8.1.4".into()),
        nueva: "n8.1.4".into(),
    };
    assert_eq!(
        describir_comprobacion(crate::plataforma::Componente::Ffmpeg, &misma),
        "ffmpeg: instalada una compilación nueva de n8.1.4."
    );
    let distinta = crate::instalador::ResultadoComprobacion::Actualizado {
        anterior: Some("n8.1.3".into()),
        nueva: "n8.1.4".into(),
    };
    assert_eq!(
        describir_comprobacion(crate::plataforma::Componente::Ffmpeg, &distinta),
        "ffmpeg: actualizado de n8.1.3 a n8.1.4."
    );
}
