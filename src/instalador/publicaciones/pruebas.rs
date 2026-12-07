//! Pruebas de `publicaciones`.

use super::*;
use crate::config::por_defecto;

/// Extracto con la forma de la respuesta real de BtbN/FFmpeg-Builds.
const RESPUESTA_BTBN: &str = r#"[
    {"tag_name": "latest", "draft": false, "prerelease": false,
     "assets": [{"name": "ffmpeg-n8.1-latest-win64-gpl-8.1.zip"}]},
    {"tag_name": "autobuild-2026-12-06-12-00", "draft": true, "prerelease": false,
     "assets": [{"name": "ffmpeg-n8.1.5-win64-gpl-8.1.zip"}]},
    {"tag_name": "autobuild-2026-12-05-12-43", "draft": false, "prerelease": false,
     "assets": [{"name": "checksums.sha256"},
                {"name": "ffmpeg-n8.1.4-3-gdda796fddf-win64-gpl-shared-8.1.zip"},
                {"name": "ffmpeg-n8.1.4-3-gdda796fddf-win64-gpl-8.1.zip"},
                {"name": "ffmpeg-n8.1.4-3-gdda796fddf-linux64-gpl-8.1.tar.xz"}]}
]"#;

#[test]
fn elige_la_publicacion_fechada_mas_reciente_no_borrador() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let Ok(lista) = interpretar(RESPUESTA_BTBN, "api") else {
        panic!("JSON válido");
    };
    let Ok(e) = elegir(&lista, &c.componentes.ffmpeg, Plataforma::Windows) else {
        panic!("debería encontrar una publicación");
    };
    assert_eq!(e.etiqueta, "autobuild-2026-12-05-12-43");
    assert_eq!(e.archivo, "ffmpeg-n8.1.4-3-gdda796fddf-win64-gpl-8.1.zip");
    assert_eq!(
        e.url_archivo.como_texto(),
        "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-12-05-12-43/ffmpeg-n8.1.4-3-gdda796fddf-win64-gpl-8.1.zip"
    );
    assert_eq!(e.nombre_lista_huellas, "checksums.sha256");
}

#[test]
fn deno_usa_una_lista_por_archivo() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let json =
        r#"[{"tag_name": "v2.9.8", "assets": [{"name": "deno-x86_64-unknown-linux-gnu.zip"}]}]"#;
    let Ok(lista) = interpretar(json, "api") else {
        panic!("JSON válido");
    };
    let Ok(e) = elegir(&lista, &c.componentes.deno, Plataforma::Linux) else {
        panic!("debería encontrar una publicación");
    };
    assert_eq!(
        e.nombre_lista_huellas,
        "deno-x86_64-unknown-linux-gnu.zip.sha256sum"
    );
}

#[test]
fn sin_archivo_compatible_es_error() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let json = r#"[{"tag_name": "2026.12.06", "assets": [{"name": "yt-dlp_macos"}]}]"#;
    let Ok(lista) = interpretar(json, "api") else {
        panic!("JSON válido");
    };
    let resultado = elegir(&lista, &c.componentes.yt_dlp, Plataforma::Linux);
    assert!(matches!(
        resultado,
        Err(Error::SinPublicacionCompatible { .. })
    ));
}

#[test]
fn etiqueta_con_recorrido_se_rechaza() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let json = r#"[{"tag_name": "../../otro", "assets": [{"name": "yt-dlp_linux"}]}]"#;
    let Ok(lista) = interpretar(json, "api") else {
        panic!("JSON válido");
    };
    assert!(elegir(&lista, &c.componentes.yt_dlp, Plataforma::Linux).is_err());
}

#[test]
fn json_no_valido_es_error() {
    assert!(interpretar("{no es json", "api").is_err());
}
