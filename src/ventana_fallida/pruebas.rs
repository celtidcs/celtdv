//! Pruebas de `ventana_fallida`.

use super::*;

const DETALLE_DE_GLOW: &str = "OpenGL(PainterError(\"egui_glow requires opengl 2.0+. \"))";

#[test]
fn el_fallo_de_la_ventana_queda_en_el_registro_y_en_un_dialogo() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let mut mostrados: Vec<(String, String)> = Vec::new();
    avisar(
        DETALLE_DE_GLOW,
        Some(temporal.path()),
        &mut |titulo, texto| {
            mostrados.push((titulo.to_string(), texto.to_string()));
        },
    );
    assert_eq!(mostrados.len(), 1);
    let (titulo, texto) = &mostrados[0];
    assert_eq!(titulo, textos::TITULO_FALLO_DE_VENTANA);
    assert!(texto.contains("OpenGL 2.0"), "{texto}");
    assert!(texto.contains(DETALLE_DE_GLOW), "{texto}");
    let anotado =
        std::fs::read_to_string(registro::ruta_archivo(temporal.path())).unwrap_or_default();
    assert!(anotado.contains(DETALLE_DE_GLOW), "{anotado}");
    assert!(anotado.contains("[ventana]"), "{anotado}");
}

#[test]
fn sin_carpeta_de_registro_se_muestra_igual() {
    let mut veces = 0;
    avisar(DETALLE_DE_GLOW, None, &mut |_, _| veces += 1);
    assert_eq!(veces, 1);
}
