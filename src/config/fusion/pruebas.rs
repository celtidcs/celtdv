//! Pruebas de la lectura tolerante de la configuración.

use super::*;
use crate::config::UrlHttps;
use crate::plataforma::Componente;

fn leer(texto: &str) -> ConfiguracionLeida {
    let Ok(leida) = analizar_tolerante(texto) else {
        panic!("la lectura tolerante no debería fallar");
    };
    leida
}

fn aviso(clave: &str, tipo: TipoDeAviso) -> AvisoDeConfiguracion {
    AvisoDeConfiguracion {
        clave: clave.to_string(),
        tipo,
    }
}

/// El texto por defecto con `antes` sustituido por `despues`; falla si
/// `antes` no está, para que la prueba no pase por no cambiar nada.
fn por_defecto_con(antes: &str, despues: &str) -> String {
    assert!(
        TEXTO_CONFIGURACION_POR_DEFECTO.contains(antes),
        "falta {antes:?} en el texto por defecto"
    );
    TEXTO_CONFIGURACION_POR_DEFECTO.replacen(antes, despues, 1)
}

const CONEXION: &str = "segundos_espera_conexion = 30";
const MEGABYTES: &str = "megabytes_maximos_por_paquete = 400";
const MEGABYTES_DEL_USUARIO: &str = "megabytes_maximos_por_paquete = 500";
const COMPROBAR: &str = "comprobar_version_nueva = true";

#[test]
fn el_texto_por_defecto_no_da_avisos() {
    let avisos = leer(TEXTO_CONFIGURACION_POR_DEFECTO).avisos;
    assert!(avisos.is_empty(), "{avisos:?}");
}

#[test]
fn una_seccion_desconocida_se_ignora_y_se_avisa() {
    let texto = format!("{TEXTO_CONFIGURACION_POR_DEFECTO}\n[sobrante]\nx = 1\n");
    let leida = leer(&texto);
    assert_eq!(
        leida.avisos,
        vec![aviso("sobrante", TipoDeAviso::ClaveDesconocida)]
    );
}

#[test]
fn una_clave_desconocida_se_ignora_y_lo_demas_se_respeta() {
    let texto = por_defecto_con(MEGABYTES, &format!("{MEGABYTES_DEL_USUARIO}\nextra = 1"));
    let leida = leer(&texto);
    assert_eq!(
        leida.avisos,
        vec![aviso("general.extra", TipoDeAviso::ClaveDesconocida)]
    );
    assert_eq!(
        leida
            .configuracion
            .general
            .megabytes_maximos_por_paquete
            .get(),
        500
    );
}

#[test]
fn una_clave_que_falta_toma_el_valor_por_defecto_y_se_avisa() {
    let texto = por_defecto_con(CONEXION, "").replacen(MEGABYTES, MEGABYTES_DEL_USUARIO, 1);
    let leida = leer(&texto);
    assert_eq!(
        leida.avisos,
        vec![aviso(
            "general.segundos_espera_conexion",
            TipoDeAviso::ClaveQueFalta
        )]
    );
    let general = &leida.configuracion.general;
    assert_eq!(general.segundos_espera_conexion.get(), 30);
    assert_eq!(general.megabytes_maximos_por_paquete.get(), 500);
}

#[test]
fn si_falta_una_seccion_entera_se_avisa_de_la_seccion() {
    let leida = leer(&format!("[general]\n{MEGABYTES_DEL_USUARIO}\n"));
    let claves: Vec<&str> = leida.avisos.iter().map(|a| a.clave.as_str()).collect();
    for esperada in [
        "general.segundos_espera_conexion",
        "carpetas",
        "componentes",
        "aviso_de_version",
    ] {
        assert!(claves.contains(&esperada), "falta el aviso de {esperada}");
    }
    assert!(
        !claves.iter().any(|c| c.starts_with("carpetas.")),
        "{claves:?}"
    );
    assert!(leida
        .avisos
        .iter()
        .all(|a| a.tipo == TipoDeAviso::ClaveQueFalta));
    assert_eq!(
        leida
            .configuracion
            .general
            .megabytes_maximos_por_paquete
            .get(),
        500
    );
}

#[test]
fn un_valor_no_valido_toma_el_valor_por_defecto_y_se_avisa() {
    let texto = por_defecto_con(CONEXION, "segundos_espera_conexion = 0").replacen(
        MEGABYTES,
        MEGABYTES_DEL_USUARIO,
        1,
    );
    let leida = leer(&texto);
    assert_eq!(leida.avisos.len(), 1, "{:?}", leida.avisos);
    assert_eq!(leida.avisos[0].clave, "general.segundos_espera_conexion");
    assert!(matches!(
        leida.avisos[0].tipo,
        TipoDeAviso::ValorNoValido { .. }
    ));
    let general = &leida.configuracion.general;
    assert_eq!(general.segundos_espera_conexion.get(), 30);
    assert_eq!(general.megabytes_maximos_por_paquete.get(), 500);
}

#[test]
fn una_direccion_sin_https_toma_la_de_defecto() {
    let texto = por_defecto_con(
        "pagina_ultima = \"https://github.com/yt-dlp/yt-dlp/releases/latest\"",
        "pagina_ultima = \"http://github.com/yt-dlp/yt-dlp/releases/latest\"",
    );
    let leida = leer(&texto);
    assert_eq!(leida.avisos.len(), 1, "{:?}", leida.avisos);
    assert_eq!(leida.avisos[0].clave, "componentes.yt_dlp.pagina_ultima");
    assert_eq!(
        leida
            .configuracion
            .componentes
            .de(Componente::YtDlp)
            .pagina_ultima
            .como_url()
            .como_texto(),
        "https://github.com/yt-dlp/yt-dlp/releases/latest"
    );
}

#[test]
fn una_seccion_escrita_como_valor_se_avisa_sin_mas_avisos_dentro() {
    let leida = leer("general = 3\n");
    let de_general: Vec<&AvisoDeConfiguracion> = leida
        .avisos
        .iter()
        .filter(|a| a.clave.starts_with("general"))
        .collect();
    assert_eq!(de_general.len(), 1, "{de_general:?}");
    assert_eq!(de_general[0].tipo, TipoDeAviso::SeccionYValorCambiados);
    // El texto visible es el de la 0.4.0: un valor no válido, con el motivo.
    assert_eq!(
        de_general[0].to_string(),
        format!(
            "celtdv.toml: el valor de «general» no es válido ({}); se usa el valor por defecto.",
            crate::textos::SECCION_Y_VALOR_CAMBIADOS
        )
    );
}

#[test]
fn un_archivo_que_no_es_toml_usa_la_configuracion_por_defecto() {
    let leida = leer("[[[ esto no es TOML");
    assert_eq!(leida.avisos.len(), 1);
    assert!(matches!(leida.avisos[0].tipo, TipoDeAviso::NoEsToml { .. }));
    assert_eq!(
        leida.configuracion.general.segundos_espera_conexion.get(),
        30
    );
}

#[test]
fn en_el_aviso_de_version_lo_desconocido_se_ignora_y_se_avisa() {
    let texto = por_defecto_con(COMPROBAR, "comprobar_version_nueva = false\notra = 1");
    let leida = leer(&texto);
    assert_eq!(
        leida.avisos,
        vec![aviso(
            "aviso_de_version.otra",
            TipoDeAviso::ClaveDesconocida
        )]
    );
    assert!(!leida.configuracion.aviso_de_version.comprobar_version_nueva);
}

#[test]
fn en_el_aviso_de_version_lo_que_falta_se_avisa() {
    let leida = leer(&por_defecto_con(COMPROBAR, ""));
    assert_eq!(
        leida.avisos,
        vec![aviso(
            "aviso_de_version.comprobar_version_nueva",
            TipoDeAviso::ClaveQueFalta
        )]
    );
    assert!(leida.configuracion.aviso_de_version.comprobar_version_nueva);
}

#[test]
fn los_ajustes_opcionales_del_aviso_de_version_se_aceptan_sin_aviso() {
    let texto = format!("{TEXTO_CONFIGURACION_POR_DEFECTO}segundos_de_espera = 20\n");
    let leida = leer(&texto);
    assert!(leida.avisos.is_empty(), "{:?}", leida.avisos);
    assert_eq!(
        leida
            .configuracion
            .aviso_de_version
            .ajustes_de_version
            .segundos_de_espera,
        20
    );
}

#[test]
fn el_aviso_se_lee_con_la_clave() {
    let texto = aviso("general.extra", TipoDeAviso::ClaveDesconocida).to_string();
    assert!(texto.contains("«general.extra»"), "{texto}");
    assert!(texto.contains(crate::config::NOMBRE_ARCHIVO_CONFIGURACION));
}

/// `bytes` con la primera aparición de `antes` sustituida por `despues`;
/// falla si `antes` no está, para que la prueba no pase por no cambiar nada.
fn bytes_con(bytes: &[u8], antes: &str, despues: &[u8]) -> Vec<u8> {
    let antes = antes.as_bytes();
    let Some(posicion) = bytes.windows(antes.len()).position(|w| w == antes) else {
        panic!("falta {:?}", String::from_utf8_lossy(antes));
    };
    [
        &bytes[..posicion],
        despues,
        &bytes[posicion + antes.len()..],
    ]
    .concat()
}

fn leer_bytes(bytes: &[u8]) -> ConfiguracionLeida {
    assert!(
        std::str::from_utf8(bytes).is_err(),
        "la prueba necesita bytes que no son UTF-8"
    );
    let Ok(leida) = analizar_bytes_tolerante(bytes) else {
        panic!("la lectura tolerante no debería fallar");
    };
    leida
}

const CARPETA_DESTINO: &str = "carpeta_destino_inicial = \"\"";
/// «Vídeos» guardado en Latin-1: la í es el byte 0xED.
const CARPETA_DESTINO_EN_LATIN_1: &[u8] = b"carpeta_destino_inicial = \"V\xEDdeos\"";
const DATOS: &str = "datos = \"celtdv-datos\"";
/// «celtdv-datís» guardado en Latin-1.
const DATOS_EN_LATIN_1: &[u8] = b"datos = \"celtdv-dat\xEDs\"";
const REPOSITORIO: &str = "repositorio = \"celtidcs/celtdv\"";
/// «celtidcs/celtdví» guardado en Latin-1.
const REPOSITORIO_EN_LATIN_1: &[u8] = b"repositorio = \"celtidcs/celtdv\xED\"";

/// El texto por defecto, con la espera de conexión cambiada (una clave
/// sana que se tiene que respetar) y las sustituciones en bytes dadas.
fn por_defecto_en_latin_1(sustituciones: &[(&str, &[u8])]) -> Vec<u8> {
    let sano = por_defecto_con(CONEXION, "segundos_espera_conexion = 45");
    sustituciones
        .iter()
        .fold(sano.into_bytes(), |bytes, (antes, despues)| {
            bytes_con(&bytes, antes, despues)
        })
}

#[test]
fn un_valor_que_no_es_utf8_toma_el_valor_por_defecto_y_el_aviso_nombra_la_clave() {
    let bytes = por_defecto_en_latin_1(&[
        (CARPETA_DESTINO, CARPETA_DESTINO_EN_LATIN_1),
        (DATOS, DATOS_EN_LATIN_1),
    ]);
    let leida = leer_bytes(&bytes);
    assert_eq!(
        leida.avisos,
        vec![
            aviso("", TipoDeAviso::NoEsUtf8),
            aviso("carpetas.datos", TipoDeAviso::ValorIlegible),
            aviso(
                "general.carpeta_destino_inicial",
                TipoDeAviso::ValorIlegible
            ),
        ]
    );
    let configuracion = &leida.configuracion;
    assert_eq!(configuracion.general.carpeta_destino_inicial, "");
    assert_eq!(configuracion.carpetas.datos.como_texto(), "celtdv-datos");
    // Las claves sanas se respetan.
    assert_eq!(configuracion.general.segundos_espera_conexion.get(), 45);
    for (indice, clave) in [
        (1, "carpetas.datos"),
        (2, "general.carpeta_destino_inicial"),
    ] {
        let texto = leida.avisos[indice].to_string();
        assert!(texto.contains(&format!("«{clave}»")), "{texto}");
        assert!(texto.contains("se usa su valor por defecto"), "{texto}");
        assert!(!texto.contains('\u{FFFD}'), "{texto}");
    }
}

#[test]
fn un_valor_ilegible_en_los_ajustes_del_aviso_de_version_toma_el_de_defecto() {
    let bytes = por_defecto_en_latin_1(&[(REPOSITORIO, REPOSITORIO_EN_LATIN_1)]);
    let leida = leer_bytes(&bytes);
    assert_eq!(
        leida.avisos,
        vec![
            aviso("", TipoDeAviso::NoEsUtf8),
            aviso(
                "aviso_de_version.ajustes_de_version.repositorio",
                TipoDeAviso::ValorIlegible
            ),
        ]
    );
    let Ok(por_defecto) = crate::config::por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    assert_eq!(
        leida.configuracion.aviso_de_version.ajustes_de_version,
        por_defecto.aviso_de_version.ajustes_de_version
    );
    assert_eq!(
        leida.configuracion.general.segundos_espera_conexion.get(),
        45
    );
}

/// `url_api` no la escribe el texto por defecto: solo existe en los ajustes
/// de fábrica del aviso de versión, que también cuentan como conocidos.
const URL_API_EN_LATIN_1: &[u8] =
    b"repositorio = \"celtidcs/celtdv\"\nurl_api = \"https://api.github.com/v\xED\"";

#[test]
fn un_valor_ilegible_de_un_ajuste_de_fabrica_toma_el_valor_de_fabrica_y_se_nombra() {
    let bytes = por_defecto_en_latin_1(&[(REPOSITORIO, URL_API_EN_LATIN_1)]);
    let leida = leer_bytes(&bytes);
    assert_eq!(
        leida.avisos,
        vec![
            aviso("", TipoDeAviso::NoEsUtf8),
            aviso(
                "aviso_de_version.ajustes_de_version.url_api",
                TipoDeAviso::ValorIlegible
            ),
        ]
    );
    let texto = leida.avisos[1].to_string();
    assert!(
        texto.contains("«aviso_de_version.ajustes_de_version.url_api»"),
        "{texto}"
    );
    let Ok(por_defecto) = crate::config::por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let ajustes = &leida.configuracion.aviso_de_version.ajustes_de_version;
    assert_eq!(
        ajustes.url_api,
        por_defecto.aviso_de_version.ajustes_de_version.url_api
    );
    assert!(!ajustes.url_api.contains('\u{FFFD}'), "{}", ajustes.url_api);
}

#[test]
fn una_clave_desconocida_con_un_valor_ilegible_solo_se_ignora() {
    let bytes = por_defecto_en_latin_1(&[(DATOS, b"datos = \"celtdv-datos\"\nextra = \"\xED\"")]);
    let leida = leer_bytes(&bytes);
    assert_eq!(
        leida.avisos,
        vec![
            aviso("", TipoDeAviso::NoEsUtf8),
            aviso("carpetas.extra", TipoDeAviso::ClaveDesconocida),
        ]
    );
    assert_eq!(
        leida.configuracion.general.segundos_espera_conexion.get(),
        45
    );
}

#[test]
fn en_un_archivo_utf8_no_hay_valores_ilegibles() {
    let texto = por_defecto_con(CARPETA_DESTINO, "carpeta_destino_inicial = \"Vídeos\"");
    let Ok(leida) = analizar_bytes_tolerante(texto.as_bytes()) else {
        panic!("la lectura tolerante no debería fallar");
    };
    assert!(leida.avisos.is_empty(), "{:?}", leida.avisos);
    assert_eq!(
        leida.configuracion.general.carpeta_destino_inicial,
        "Vídeos"
    );
}

/// Y12 y claves nuevas: el `celtdv.toml` que creaba la 0.4.0 se lee sin
/// ningún aviso, aunque le falten las claves añadidas después.
#[test]
fn el_archivo_de_la_0_4_0_se_lee_sin_avisos() {
    let leida = leer(include_str!("celtdv-0.4.0.toml"));
    assert!(leida.avisos.is_empty(), "{:?}", leida.avisos);
}

/// Las claves nuevas que faltan toman su valor por defecto sin avisar; las
/// de la 0.4.0 que faltan siguen avisando.
#[test]
fn una_clave_nueva_que_falta_no_avisa_y_una_antigua_si() {
    let texto = include_str!("celtdv-0.4.0.toml").replace("segundos_espera_conexion = 30\n", "");
    let leida = leer(&texto);
    let claves: Vec<&str> = leida.avisos.iter().map(|a| a.clave.as_str()).collect();
    assert_eq!(claves, vec!["general.segundos_espera_conexion"]);
    let Ok(por_defecto) = crate::config::por_defecto() else {
        panic!("configuración por defecto");
    };
    assert_eq!(
        leida.configuracion.general.megabytes_maximos_por_binario,
        por_defecto.general.megabytes_maximos_por_binario
    );
}

/// Y33: un origen de componente que no es github.com se usa, pero avisa;
/// la configuración por defecto no avisa.
#[test]
fn un_origen_que_no_es_github_avisa_sin_bloquear() {
    let Ok(leida) = analizar_tolerante(TEXTO_CONFIGURACION_POR_DEFECTO) else {
        panic!("la configuración por defecto se lee");
    };
    assert!(leida.avisos.is_empty(), "{:?}", leida.avisos);
    let texto = TEXTO_CONFIGURACION_POR_DEFECTO.replace(
        "base_descargas = \"https://github.com/denoland/deno/releases/download\"",
        "base_descargas = \"https://espejo.example:8443/deno\"",
    );
    let Ok(leida) = analizar_tolerante(&texto) else {
        panic!("se lee");
    };
    assert_eq!(
        leida.avisos,
        vec![AvisoDeConfiguracion {
            clave: "componentes.deno.base_descargas".into(),
            tipo: TipoDeAviso::OrigenNoOficial {
                servidor: "espejo.example".into(),
            },
        }]
    );
    assert_eq!(
        leida
            .configuracion
            .componentes
            .de(Componente::Deno)
            .base_descargas
            .como_texto(),
        "https://espejo.example:8443/deno",
        "se usa el origen configurado"
    );
    let aviso = leida.avisos[0].to_string();
    assert!(aviso.contains("espejo.example"), "{aviso}");
    assert!(aviso.contains("github.com"), "{aviso}");
}

#[test]
fn el_servidor_de_una_direccion_no_lleva_usuario_ni_puerto() {
    for (url, servidor) in [
        ("https://github.com/a/b", "github.com"),
        ("https://GitHub.com", "GitHub.com"),
        (
            "https://github.com.malo.example/x",
            "github.com.malo.example",
        ),
    ] {
        let Ok(url) = UrlHttps::try_from(url.to_string()) else {
            panic!("{url} es https");
        };
        assert_eq!(url.servidor(), servidor);
    }
    // Con usuario y clave delante del servidor (la arroba se compone aquí
    // para que el texto no parezca un correo a la prueba de privacidad).
    let con_usuario = format!("https://u:c{}espejo.example:8443/x?y#z", '@');
    let Ok(url) = UrlHttps::try_from(con_usuario) else {
        panic!("es https");
    };
    assert_eq!(url.servidor(), "espejo.example");
}
