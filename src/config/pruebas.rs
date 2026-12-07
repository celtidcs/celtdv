//! Pruebas de `config`.

use super::*;

#[test]
fn la_configuracion_por_defecto_es_valida() {
    let configuracion = por_defecto();
    assert!(configuracion.is_ok(), "{configuracion:?}");
}

#[test]
fn los_origenes_por_defecto_son_https() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    for componente in Componente::TODOS {
        let origen = c.componentes.de(componente);
        assert!(origen
            .api_releases
            .como_texto()
            .starts_with("https://api.github.com/"));
        assert!(origen
            .base_descargas
            .como_texto()
            .starts_with("https://github.com/"));
    }
    assert_eq!(
        c.componentes.yt_dlp.segundos_entre_comprobaciones(),
        24 * 3600
    );
    assert_eq!(
        c.componentes.ffmpeg.segundos_entre_comprobaciones(),
        30 * 24 * 3600
    );
}

#[test]
fn el_patron_con_comodin_encaja() {
    let Ok(p) = PatronArchivo::try_from("ffmpeg-n8.1*-win64-gpl-8.1.zip".to_string()) else {
        panic!("patrón válido");
    };
    assert!(p.encaja("ffmpeg-n8.1.4-3-gdda796fddf-win64-gpl-8.1.zip"));
    assert!(p.encaja("ffmpeg-n8.1-latest-win64-gpl-8.1.zip"));
    assert!(!p.encaja("ffmpeg-n8.1.4-win64-gpl-shared-8.1.zip"));
    assert!(!p.encaja("ffmpeg-n9.1-win64-gpl-9.1.zip"));
    let Ok(exacto) = PatronArchivo::try_from("yt-dlp.exe".to_string()) else {
        panic!("patrón válido");
    };
    assert!(exacto.encaja("yt-dlp.exe"));
    assert!(!exacto.encaja("yt-dlp_x86.exe"));
}

#[test]
fn patrones_no_validos_se_rechazan() {
    for malo in ["", "a/b", "..", "a*b*c", "a b", "..\\x"] {
        assert!(
            PatronArchivo::try_from(malo.to_string()).is_err(),
            "debería rechazar {malo:?}"
        );
    }
    assert!(PlantillaHuellas::try_from("{archivo}.sha256sum".to_string()).is_ok());
    assert!(PlantillaHuellas::try_from("../SUMS".to_string()).is_err());
}

#[test]
fn huella_mal_formada_se_rechaza() {
    assert!(HuellaSha256::try_from("abc".to_string()).is_err());
    assert!(HuellaSha256::try_from("z".repeat(64)).is_err());
}

#[test]
fn huella_en_mayusculas_se_normaliza() {
    let Ok(h) = HuellaSha256::try_from("AB".repeat(32)) else {
        panic!("debería aceptarse");
    };
    assert_eq!(h.como_texto(), "ab".repeat(32));
}

#[test]
fn url_sin_https_se_rechaza() {
    assert!(UrlHttps::try_from("http://ejemplo.org/a".to_string()).is_err());
    assert!(UrlHttps::try_from("https://".to_string()).is_err());
    assert!(UrlHttps::try_from("https://ejemplo.org/a b".to_string()).is_err());
    assert!(UrlHttps::try_from("https://ejemplo.org/a".to_string()).is_ok());
}

#[test]
fn nombres_de_carpeta_con_recorrido_se_rechazan() {
    for malo in ["", ".", "..", "a/b", "a\\b", "/abs", "../fuera"] {
        assert!(
            NombreCarpeta::try_from(malo.to_string()).is_err(),
            "debería rechazar {malo:?}"
        );
    }
    assert!(NombreCarpeta::try_from("datos".to_string()).is_ok());
}

#[test]
fn campo_desconocido_se_rechaza() {
    let texto = format!("{TEXTO_CONFIGURACION_POR_DEFECTO}\n[sobrante]\nx = 1\n");
    assert!(analizar(&texto, Path::new("x.toml")).is_err());
}

#[test]
fn tiempo_cero_se_rechaza() {
    let texto = TEXTO_CONFIGURACION_POR_DEFECTO.replace(
        "segundos_espera_conexion = 30",
        "segundos_espera_conexion = 0",
    );
    assert_ne!(texto, TEXTO_CONFIGURACION_POR_DEFECTO);
    assert!(analizar(&texto, Path::new("x.toml")).is_err());
}
