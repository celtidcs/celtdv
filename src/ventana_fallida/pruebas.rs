//! Pruebas de `ventana_fallida`.

use super::*;

const DETALLE_DE_GLOW: &str = "OpenGL(PainterError(\"egui_glow requires opengl 2.0+. \"))";

#[test]
fn el_fallo_de_la_ventana_queda_en_el_registro_y_en_un_dialogo() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let mut mostrados: Vec<(String, String)> = Vec::new();
    let registro = ArchivoDeRegistro::nuevo(temporal.path(), u64::MAX);
    avisar(DETALLE_DE_GLOW, Some(&registro), &mut |titulo, texto| {
        mostrados.push((titulo.to_string(), texto.to_string()));
    });
    assert_eq!(mostrados.len(), 1);
    let (titulo, texto) = &mostrados[0];
    assert_eq!(*titulo, textos::titulo_fallo_de_ventana());
    assert_eq!(titulo, "CeltDV no puede abrir su ventana");
    assert!(texto.contains("OpenGL 2.0"), "{texto}");
    assert!(texto.contains(DETALLE_DE_GLOW), "{texto}");
    let anotado = std::fs::read_to_string(registro.ruta()).unwrap_or_default();
    assert!(anotado.contains(DETALLE_DE_GLOW), "{anotado}");
    assert!(anotado.contains("[ventana]"), "{anotado}");
}

#[test]
fn sin_carpeta_de_registro_se_muestra_igual() {
    let mut veces = 0;
    avisar(DETALLE_DE_GLOW, None, &mut |_, _| veces += 1);
    assert_eq!(veces, 1);
}
