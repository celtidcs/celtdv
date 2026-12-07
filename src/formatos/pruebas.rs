//! Pruebas de `formatos`.

use super::*;

const VIDEO: &str = include_str!("../../tests/datos/video_formatos.json");
const LISTA: &str = include_str!("../../tests/datos/lista_plana.json");

fn r(alto: u32, fps: Option<u32>) -> Resolucion {
    Resolucion { alto, fps }
}

#[test]
fn lista_las_resoluciones_reales_de_mayor_a_menor_sin_duplicados() {
    let Ok(InfoConsulta::Video {
        titulo,
        resoluciones,
    }) = analizar(VIDEO)
    else {
        panic!("debería ser un vídeo");
    };
    assert_eq!(titulo, "Vídeo de ejemplo");
    assert_eq!(
        resoluciones,
        vec![
            r(2160, Some(60)),
            r(1440, None),
            r(1080, Some(60)),
            r(720, Some(60)),
            r(720, Some(30)),
            r(480, Some(30)),
            r(360, Some(30)),
        ]
    );
}

#[test]
fn la_lista_conserva_el_orden_y_omite_entradas_sin_url() {
    let Ok(InfoConsulta::Lista { titulo, entradas }) = analizar(LISTA) else {
        panic!("debería ser una lista");
    };
    assert_eq!(titulo, "Lista de ejemplo");
    let titulos: Vec<_> = entradas.iter().map(|e| e.titulo.as_str()).collect();
    assert_eq!(titulos, vec!["Primero", "bbb", "Cuarto"]);
    assert_eq!(
        entradas[2].url.como_texto(),
        "https://www.youtube.com/watch?v=ddd"
    );
}

#[test]
fn json_no_valido_es_error() {
    assert!(analizar("[").is_err());
}
