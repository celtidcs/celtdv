//! Pruebas de `causa_de_ytdlp`, con las líneas reales de error que dio
//! yt-dlp 2026.12.06 al descargar de varios sitios.

use super::*;

#[test]
fn reconoce_las_causas_reales() {
    let casos = [
        (
            "ERROR: [instagram:story] You need to log in to access this content. Use --cookies-from-browser or --cookies for the authentication.",
            CausaConocida::ExigeSesion,
        ),
        (
            "ERROR: [vimeo] 68375962: This video is protected by a password, use the --video-password option",
            CausaConocida::ExigeSesion,
        ),
        (
            "ERROR: Unsupported URL: https://www.wikipedia.org/",
            CausaConocida::SitioNoAdmitido,
        ),
        (
            "ERROR: [vimeo] 56015672: Unable to download webpage: HTTP Error 404: Not Found (caused by <HTTPError 404: Not Found>)",
            CausaConocida::NoDisponible,
        ),
        (
            "ERROR: [dailymotion] x2iuewm: Not found.",
            CausaConocida::NoDisponible,
        ),
        (
            "ERROR: [generic] video: Unable to download webpage: ('Connection aborted.', ConnectionResetError(104, 'Connection reset by peer'))",
            CausaConocida::SinConexion,
        ),
        (
            "ERROR: [youtube] abc: The uploader has not made this video available in your country",
            CausaConocida::BloqueadoEnElPais,
        ),
        (
            "ERROR: [vimeo] 76979871: The web client only works when logged-in. Use --cookies, --cookies-from-browser, --username and --password, --netrc-cmd, or --netrc (vimeo) to provide account credentials.",
            CausaConocida::ExigeSesion,
        ),
        (
            // Solo la primera frase: «logged-in» debe bastar sin «--cookies».
            "ERROR: [vimeo] 76979871: The web client only works when logged-in.",
            CausaConocida::ExigeSesion,
        ),
        (
            "ERROR: [vimeo] 54469442: Got HTTP Error 403 when using impersonate target \"chrome-152:windows-10\". If you are using a data center IP or VPN/proxy, your IP may be blocked",
            CausaConocida::Rechazada,
        ),
        (
            "ERROR: [example] abc: This video is DRM protected",
            CausaConocida::ProtegidoConDrm,
        ),
    ];
    for (linea, causa) in casos {
        assert_eq!(causa_conocida(linea), Some(causa), "{linea}");
    }
}

#[test]
fn un_error_desconocido_queda_sin_clasificar() {
    for linea in [
        "ERROR: [generic] Unable to download webpage",
        "ERROR: Postprocessing: Conversion failed!",
        "",
    ] {
        assert_eq!(causa_conocida(linea), None, "{linea}");
    }
}

#[test]
fn la_primera_causa_que_encaja_decide() {
    // Un vídeo con DRM que además pide sesión es DRM: iniciar sesión no lo
    // arreglaría.
    assert_eq!(
        causa_conocida("ERROR: This video is DRM protected; log in to watch it"),
        Some(CausaConocida::ProtegidoConDrm)
    );
}

/// C2: los fallos habituales que faltaban. Las tres primeras líneas son
/// salidas reales de yt-dlp 2026.12.06 en las pruebas por inspección; las
/// demás llevan el texto que yt-dlp 2026.12.06 escribe o reconoce en su
/// código (citado en el registro de la entrega).
#[test]
fn reconoce_los_fallos_habituales() {
    let casos = [
        (
            "ERROR: [youtube] BaW_jenozKc: This video is unavailable.",
            CausaConocida::NoDisponible,
        ),
        (
            "ERROR: [vimeo] 1084537: Unable to download webpage: HTTP Error 401: Unauthorized (caused by <HTTPError 401: Unauthorized>).",
            CausaConocida::Rechazada,
        ),
        (
            "ERROR: [soundcloud] jaimemf/youtube-dl-test-video-a-y-baw: Unable to download JSON metadata: HTTP Error 404: Not Found (caused by <HTTPError 404: Not Found>)",
            CausaConocida::NoDisponible,
        ),
        (
            "ERROR: [iwara] abc: Private video. Login if you have permissions to watch. Use --cookies-from-browser or --cookies for the authentication.",
            CausaConocida::Privado,
        ),
        (
            "ERROR: [youtube] abc: Sign in to confirm your age. This video may be inappropriate for some users.",
            CausaConocida::RestringidoPorEdad,
        ),
        (
            "ERROR: [rcti] abc: This live event has ended.",
            CausaConocida::DirectoNoDisponible,
        ),
        (
            "ERROR: [chzzk] abc: The channel is not currently live",
            CausaConocida::DirectoNoDisponible,
        ),
        (
            "ERROR: [eplus] abc: This live event will begin at 2026-12-24 20:00:00 JST",
            CausaConocida::DirectoNoDisponible,
        ),
        (
            "ERROR: [generic] Unable to download webpage: Connection to ejemplo.invalid timed out. (connect timeout=20.0)",
            CausaConocida::TiempoAgotado,
        ),
    ];
    for (linea, causa) in casos {
        assert_eq!(causa_conocida(linea), Some(causa), "{linea}");
    }
}

/// C2: un formato que no existe no es un vídeo que no existe.
#[test]
fn un_formato_no_disponible_no_es_un_video_no_disponible() {
    assert_eq!(
        causa_conocida("ERROR: [youtube] abc: Requested format is not available. Use --list-formats for a list of available formats"),
        None
    );
}
