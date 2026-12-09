//! Pruebas de `ilegibles`.

use super::*;

fn tabla(texto: &str) -> Table {
    match toml::from_str(texto) {
        Ok(tabla) => tabla,
        Err(e) => panic!("TOML de la prueba no válido: {e}"),
    }
}

#[test]
fn un_texto_con_el_caracter_de_sustitucion_es_ilegible() {
    assert!(es_ilegible(&Value::String("V\u{FFFD}deos".into())));
    assert!(!es_ilegible(&Value::String("Vídeos".into())));
    assert!(es_ilegible(&Value::Array(vec![
        Value::Integer(1),
        Value::String("\u{FFFD}".into()),
    ])));
    assert!(es_ilegible(&Value::Table(tabla("a = \"x\u{FFFD}\""))));
    assert!(!es_ilegible(&Value::Integer(7)));
    assert!(!es_ilegible(&Value::Boolean(true)));
}

#[test]
fn solo_las_claves_conocidas_con_un_valor_ilegible_se_devuelven_con_su_valor_por_defecto() {
    let conocida =
        tabla("[general]\ncarpeta = \"\"\nespera = 30\n[carpetas]\ndatos = \"celtdv-datos\"\n");
    let usuario = tabla(
        "[general]\ncarpeta = \"V\u{FFFD}deos\"\nespera = 45\ndesconocida = \"\u{FFFD}\"\n\
         [carpetas]\ndatos = \"dat\u{FFFD}s\"\n",
    );
    assert_eq!(
        buscar(&usuario, &conocida),
        vec![
            Ilegible {
                tramo: vec!["carpetas".into(), "datos".into()],
                por_defecto: Value::String("celtdv-datos".into()),
            },
            Ilegible {
                tramo: vec!["general".into(), "carpeta".into()],
                por_defecto: Value::String(String::new()),
            },
        ]
    );
}

#[test]
fn una_seccion_escrita_como_valor_ilegible_no_se_devuelve() {
    let conocida = tabla("[general]\nespera = 30\n");
    let usuario = tabla("general = \"\u{FFFD}\"\n");
    assert!(buscar(&usuario, &conocida).is_empty());
}

#[test]
fn sin_caracteres_de_sustitucion_no_hay_ilegibles() {
    let conocida = tabla("[general]\ncarpeta = \"\"\n");
    let usuario = tabla("[general]\ncarpeta = \"Vídeos\"\n");
    assert!(buscar(&usuario, &conocida).is_empty());
}
