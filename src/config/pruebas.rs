//! Pruebas de `config`.

use super::*;
use crate::plataforma::Componente;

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
            .pagina_ultima
            .como_url()
            .como_texto()
            .starts_with("https://github.com/"));
        assert!(origen
            .base_descargas
            .como_texto()
            .starts_with("https://github.com/"));
    }
    assert_eq!(
        c.componentes
            .de(Componente::YtDlp)
            .segundos_entre_comprobaciones(),
        24 * 3600
    );
    assert_eq!(
        c.componentes
            .de(Componente::Ffmpeg)
            .segundos_entre_comprobaciones(),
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

/// La lectura estricta, la del texto por defecto, rechaza lo que no
/// conoce. El archivo del usuario se lee con `analizar_tolerante`, que lo
/// ignora y avisa (pruebas de `fusion`).
#[test]
fn la_lectura_estricta_rechaza_un_campo_desconocido() {
    let texto = format!("{TEXTO_CONFIGURACION_POR_DEFECTO}\n[sobrante]\nx = 1\n");
    assert!(analizar(&texto, Path::new("x.toml")).is_err());
}

#[test]
fn un_archivo_del_usuario_no_valido_se_lee_con_avisos_y_no_se_toca() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta = temporal.path().join(NOMBRE_ARCHIVO_CONFIGURACION);
    let contenido = "[general]\nsegundos_espera_conexion = 0\ndesconocida = 1\n";
    assert!(fs::write(&ruta, contenido).is_ok());
    let Ok(leida) = cargar_o_crear(&ruta) else {
        panic!("un archivo con errores no impide arrancar");
    };
    assert_ne!(leida.avisos.len(), 0);
    assert_eq!(
        leida.configuracion.general.segundos_espera_conexion.get(),
        30
    );
    assert_eq!(fs::read_to_string(&ruta).ok().as_deref(), Some(contenido));
}

#[test]
fn un_archivo_que_no_es_toml_no_se_sobrescribe() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta = temporal.path().join(NOMBRE_ARCHIVO_CONFIGURACION);
    let contenido = "[[[ esto no es TOML";
    assert!(fs::write(&ruta, contenido).is_ok());
    assert!(cargar_o_crear(&ruta).is_ok());
    assert_eq!(fs::read_to_string(&ruta).ok().as_deref(), Some(contenido));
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

#[test]
fn la_pagina_ultima_tiene_que_terminar_en_releases_latest() {
    for mala in [
        "https://api.github.com/repos/yt-dlp/yt-dlp/releases?per_page=10",
        "https://github.com/yt-dlp/yt-dlp/releases",
        "https:///releases/latest",
        "http://github.com/yt-dlp/yt-dlp/releases/latest",
    ] {
        assert!(
            PaginaUltima::try_from(mala.to_string()).is_err(),
            "debería rechazar {mala:?}"
        );
    }
    let Ok(pagina) =
        PaginaUltima::try_from("https://github.com/yt-dlp/yt-dlp/releases/latest".to_string())
    else {
        panic!("página válida");
    };
    assert_eq!(
        pagina.prefijo_de_etiqueta(),
        "https://github.com/yt-dlp/yt-dlp/releases/tag/"
    );
}

#[test]
fn ffmpeg_sale_del_repositorio_nuevo_de_ffmpeg_builds() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let ffmpeg = c.componentes.de(Componente::Ffmpeg);
    assert_eq!(
        ffmpeg.pagina_ultima.como_url().como_texto(),
        "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/latest"
    );
    assert_eq!(
        ffmpeg.base_descargas.como_texto(),
        "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download"
    );
    assert!(!TEXTO_CONFIGURACION_POR_DEFECTO.contains("BtbN"));
}

/// Comentario «# Vídeos» guardado en Latin-1: la í es el byte 0xED, que no
/// es UTF-8 válido por sí solo.
const COMENTARIO_EN_LATIN_1: &[u8] = b"# V\xEDdeos\n";

#[test]
fn un_archivo_en_latin_1_se_lee_con_aviso_y_no_se_toca() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta = temporal.path().join(NOMBRE_ARCHIVO_CONFIGURACION);
    let mut contenido = COMENTARIO_EN_LATIN_1.to_vec();
    contenido.extend_from_slice(
        TEXTO_CONFIGURACION_POR_DEFECTO
            .replace(
                "segundos_espera_conexion = 30",
                "segundos_espera_conexion = 45",
            )
            .as_bytes(),
    );
    assert!(std::str::from_utf8(&contenido).is_err());
    assert!(fs::write(&ruta, &contenido).is_ok());
    let leida = match cargar_o_crear(&ruta) {
        Ok(leida) => leida,
        Err(e) => panic!("debería arrancar con un aviso: {e}"),
    };
    assert_eq!(
        leida.avisos.first().map(|a| &a.tipo),
        Some(&TipoDeAviso::NoEsUtf8),
        "{:?}",
        leida.avisos
    );
    assert_eq!(leida.avisos.len(), 1, "{:?}", leida.avisos);
    // El resto del archivo, que sí se entiende, se sigue usando.
    assert_eq!(
        leida.configuracion.general.segundos_espera_conexion.get(),
        45
    );
    let texto = crate::textos::describir_aviso_de_configuracion(&leida.avisos[0]);
    assert!(
        texto.contains("UTF-8") && texto.contains("no se toca"),
        "{texto}"
    );
    // El aviso dice en español qué le pasa al archivo.
    assert!(
        texto.starts_with(&format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION} no está guardado en UTF-8: se ha leído cambiando por"
        )),
        "{texto}"
    );
    assert_eq!(fs::read(&ruta).ok(), Some(contenido));
}

/// Carpeta de datos «celtdv-datís» guardada en Latin-1.
const DATOS_EN_LATIN_1: &[u8] = b"datos = \"celtdv-dat\xEDs\"";

#[test]
fn un_valor_en_latin_1_toma_el_valor_por_defecto_se_nombra_y_no_se_toca() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta = temporal.path().join(NOMBRE_ARCHIVO_CONFIGURACION);
    let sano = TEXTO_CONFIGURACION_POR_DEFECTO.replace(
        "segundos_espera_conexion = 30",
        "segundos_espera_conexion = 45",
    );
    let Some((antes, despues)) = sano.split_once("datos = \"celtdv-datos\"") else {
        panic!("falta la carpeta de datos en el texto por defecto");
    };
    let contenido = [antes.as_bytes(), DATOS_EN_LATIN_1, despues.as_bytes()].concat();
    assert!(std::str::from_utf8(&contenido).is_err());
    assert!(fs::write(&ruta, &contenido).is_ok());
    let leida = match cargar_o_crear(&ruta) {
        Ok(leida) => leida,
        Err(e) => panic!("debería arrancar con un aviso: {e}"),
    };
    let tipos: Vec<&TipoDeAviso> = leida.avisos.iter().map(|a| &a.tipo).collect();
    assert_eq!(
        tipos,
        vec![&TipoDeAviso::NoEsUtf8, &TipoDeAviso::ValorIlegible],
        "{:?}",
        leida.avisos
    );
    assert_eq!(leida.avisos[1].clave, "carpetas.datos");
    let texto = crate::textos::describir_aviso_de_configuracion(&leida.avisos[1]);
    assert!(texto.contains("«carpetas.datos»"), "{texto}");
    assert_eq!(
        leida.configuracion.carpetas.datos.como_texto(),
        "celtdv-datos"
    );
    assert_eq!(
        leida.configuracion.general.segundos_espera_conexion.get(),
        45
    );
    assert_eq!(fs::read(&ruta).ok(), Some(contenido));
}

#[test]
fn un_archivo_que_no_es_texto_usa_la_configuracion_por_defecto_y_avisa() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta = temporal.path().join(NOMBRE_ARCHIVO_CONFIGURACION);
    let basura: Vec<u8> = vec![0xFF, 0xFE, 0x00, 0x9F, 0x80, b'[', 0xC3];
    assert!(fs::write(&ruta, &basura).is_ok());
    let leida = match cargar_o_crear(&ruta) {
        Ok(leida) => leida,
        Err(e) => panic!("debería arrancar con un aviso: {e}"),
    };
    assert_eq!(
        leida.avisos.first().map(|a| &a.tipo),
        Some(&TipoDeAviso::NoEsUtf8)
    );
    assert!(
        leida
            .avisos
            .iter()
            .any(|a| matches!(a.tipo, TipoDeAviso::NoEsToml { .. })),
        "{:?}",
        leida.avisos
    );
    assert_eq!(
        leida.configuracion.general.segundos_espera_conexion.get(),
        30
    );
    assert_eq!(fs::read(&ruta).ok(), Some(basura));
}

#[test]
fn el_repositorio_por_defecto_es_el_de_la_identidad_del_programa() {
    let linea = format!("repositorio = \"{}\"", crate::identidad::REPOSITORIO);
    assert!(TEXTO_CONFIGURACION_POR_DEFECTO.contains(&linea));
}

/// Y12: la sección de componentes tiene que tener uno por componente de la
/// tabla, ni más ni menos.
#[test]
fn los_componentes_tienen_que_ser_los_de_la_tabla() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto");
    };
    let origen = c.componentes.de(Componente::Deno).clone();
    let completos: BTreeMap<String, OrigenComponente> = crate::componentes::DESCRIPTORES
        .iter()
        .map(|d| (d.clave_de_configuracion.to_string(), origen.clone()))
        .collect();
    assert!(Componentes::try_from(completos.clone()).is_ok());
    let mut sin_ffmpeg = completos.clone();
    sin_ffmpeg.remove("ffmpeg");
    assert!(matches!(
        Componentes::try_from(sin_ffmpeg),
        Err(Error::ValorNoValido { valor, .. }) if valor == "ffmpeg"
    ));
    let mut con_otro = completos;
    con_otro.insert("otro".into(), origen);
    assert!(matches!(
        Componentes::try_from(con_otro),
        Err(Error::ValorNoValido { valor, .. }) if valor == "otro"
    ));
}
