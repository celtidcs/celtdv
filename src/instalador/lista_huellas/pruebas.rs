//! Pruebas de `lista_huellas`.

use super::*;

const HUELLA_A: &str = "ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5";
const HUELLA_B: &str = "babeaad74de6d6457ea026b3934fff8de57e0d65a353d93895957af07c427046";

#[test]
fn encuentra_la_huella_por_nombre_exacto() {
    let lista = format!("{HUELLA_A}  yt-dlp.exe\n{HUELLA_B}  yt-dlp_linux\n");
    let huella = buscar(&lista, "yt-dlp_linux", FormatoHuellas::Sha256sum);
    assert_eq!(
        huella.map(|h| h.como_texto().to_string()),
        Some(HUELLA_B.into())
    );
}

#[test]
fn acepta_la_marca_de_modo_binario() {
    let lista = format!("{HUELLA_A} *yt-dlp.exe\n");
    assert!(buscar(&lista, "yt-dlp.exe", FormatoHuellas::Sha256sum).is_some());
}

#[test]
fn archivo_ausente_no_tiene_huella() {
    let lista = format!("{HUELLA_A}  yt-dlp.exe\n");
    assert!(buscar(&lista, "yt-dlp", FormatoHuellas::Sha256sum).is_none());
    assert!(buscar(&lista, "yt-dlp.ex", FormatoHuellas::Sha256sum).is_none());
}

#[test]
fn huella_unica_en_formato_de_powershell() {
    let lista = format!(
        "\r\nAlgorithm : SHA256\r\nHash      : {}\r\nPath      : {}:\\a\\deno.zip\r\n",
        HUELLA_A.to_uppercase(),
        // Letra de unidad compuesta aquí para que el archivo no
        // contenga una ruta del equipo.
        'C'
    );
    let huella = buscar(&lista, "deno.zip", FormatoHuellas::HuellaUnica);
    assert_eq!(
        huella.map(|h| h.como_texto().to_string()),
        Some(HUELLA_A.into())
    );
}

#[test]
fn dos_huellas_en_formato_unico_es_ambiguo() {
    let lista = format!("{HUELLA_A}\n{HUELLA_B}\n");
    assert!(buscar(&lista, "x", FormatoHuellas::HuellaUnica).is_none());
}

#[test]
fn nombres_de_la_lista_sin_marca_de_modo_binario() {
    let lista = format!("{HUELLA_A}  yt-dlp.exe\n{HUELLA_B} *yt-dlp_linux\nbasura\n");
    assert_eq!(
        nombres(&lista, FormatoHuellas::Sha256sum),
        vec!["yt-dlp.exe", "yt-dlp_linux"]
    );
    assert!(nombres(&lista, FormatoHuellas::HuellaUnica).is_empty());
}
