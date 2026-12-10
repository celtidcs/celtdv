//! Pruebas de `registro`.

use super::*;
use crate::errores::Error;
use std::io;

#[test]
fn la_linea_incluye_fecha_origen_y_causa() {
    let error = Error::Disco {
        ruta: PathBuf::from("x"),
        origen: io::Error::new(io::ErrorKind::PermissionDenied, "denegado"),
    };
    let linea = componer_linea(42, "instalador", &error);
    assert!(
        linea.starts_with("1970-01-01T00:00:42Z [instalador] "),
        "{linea}"
    );
    assert!(linea.ends_with(" <- denegado"));
}

#[test]
fn la_fecha_es_iso_8601_en_utc() {
    // 2026-12-10 02:01:01 UTC.
    assert_eq!(fecha_legible(1_796_868_061), "2026-12-10T02:01:01Z");
    assert_eq!(fecha_legible(0), "1970-01-01T00:00:00Z");
}

#[test]
fn rota_solo_si_no_esta_vacio_y_pasaria_del_maximo() {
    assert!(!hay_que_rotar(0, 500, 100), "vacío nunca rota");
    assert!(!hay_que_rotar(50, 50, 100), "justo en el máximo, no");
    assert!(hay_que_rotar(50, 51, 100));
    assert!(hay_que_rotar(u64::MAX, 1, 100));
}

#[test]
fn al_pasar_del_maximo_el_anterior_queda_en_errores_log_1() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let registro = ArchivoDeRegistro::nuevo(temporal.path(), 60);
    registro.anotar_aviso("a", &"primera");
    registro.anotar_aviso("b", &"segunda");
    let actual = fs::read_to_string(registro.ruta()).unwrap_or_default();
    let anterior =
        fs::read_to_string(temporal.path().join(NOMBRE_ARCHIVO_ANTERIOR)).unwrap_or_default();
    assert!(anterior.contains("[a] primera"), "{anterior}");
    assert!(actual.contains("[b] segunda"), "{actual}");
    assert!(!actual.contains("primera"), "{actual}");
}

/// C7: un fallo de yt-dlp, que en la ventana ocupa dos líneas (la
/// explicación y el detalle técnico), queda en el registro en una sola
/// línea, con su fecha delante.
#[test]
fn un_fallo_de_varias_lineas_ocupa_una_sola_en_el_registro() {
    let error = Error::ProcesoFallido {
        programa: PathBuf::from("yt-dlp"),
        codigo: Some(1),
        ultimo_error: Some("ERROR: [youtube] abc: This video is unavailable.".into()),
    };
    assert!(
        error.to_string().contains('\n'),
        "la ventana lo parte en dos"
    );
    let linea = componer_linea(42, "descarga", &error);
    assert!(!linea.contains(['\n', '\r']), "{linea:?}");
    assert!(
        linea.starts_with("1970-01-01T00:00:42Z [descarga] "),
        "{linea}"
    );
    assert!(
        linea.contains(". Detalle técnico: ERROR: [youtube] abc: This video is unavailable."),
        "{linea}"
    );
}

/// C7: también los avisos y las causas quedan en una sola línea.
#[test]
fn en_una_linea_junta_las_lineas_con_un_espacio() {
    assert_eq!(en_una_linea("Uno.\nDos: tres"), "Uno. Dos: tres");
    assert_eq!(en_una_linea("  a \r\n\n b  "), "a b");
    assert_eq!(en_una_linea("sin saltos"), "sin saltos");
    let aviso = componer_aviso(42, "version", &"primera\nsegunda");
    assert_eq!(aviso, "1970-01-01T00:00:42Z [version] primera segunda");
}

/// C9: también la causa encadenada de varias líneas queda en la misma
/// línea del registro.
#[test]
fn una_causa_de_varias_lineas_tambien_ocupa_una_sola() {
    let error = Error::Disco {
        ruta: PathBuf::from("x"),
        origen: io::Error::other("primera\nsegunda"),
    };
    let linea = componer_linea(42, "instalador", &error);
    assert!(!linea.contains(['\n', '\r']), "{linea:?}");
    assert!(linea.ends_with(" <- primera segunda"), "{linea}");
}
