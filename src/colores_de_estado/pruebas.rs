//! Pruebas de `colores_de_estado`: el contraste se calcula, no se supone.

use eframe::egui::Visuals;

use super::*;

/// Margen de las comparaciones de números reales.
const TOLERANCIA: f64 = 1e-3;

#[test]
fn el_contraste_de_wcag_da_los_valores_conocidos() {
    // Blanco sobre negro es 21:1 y un color consigo mismo, 1:1 (WCAG 2.1).
    assert!((contraste(Color32::WHITE, Color32::BLACK) - 21.0).abs() < TOLERANCIA);
    assert!((contraste(Color32::BLACK, Color32::WHITE) - 21.0).abs() < TOLERANCIA);
    assert!((contraste(Color32::RED, Color32::RED) - 1.0).abs() < TOLERANCIA);
    // Gris 118 sobre blanco es 4,54:1, el gris más claro que cumple AA.
    let gris = Color32::from_gray(118);
    assert!((contraste(gris, Color32::WHITE) - 4.54).abs() < 0.01);
    assert!((luminancia(Color32::from_rgb(255, 0, 0)) - PESO_ROJO).abs() < TOLERANCIA);
}

#[test]
fn cada_estado_se_lee_en_el_tema_oscuro_y_en_el_claro() {
    for (oscuro, visuales) in [(true, Visuals::dark()), (false, Visuals::light())] {
        assert_eq!(visuales.dark_mode, oscuro);
        for fondo in [visuales.panel_fill, visuales.window_fill] {
            for tono in Tono::TODOS {
                let c = contraste(color(tono, oscuro), fondo);
                assert!(
                    c >= CONTRASTE_MINIMO,
                    "{tono:?} con tema oscuro = {oscuro}: {c:.2}:1 sobre {fondo:?}"
                );
            }
        }
    }
}

#[test]
fn el_amarillo_y_el_rojo_de_antes_no_cumplian() {
    // Los colores de la 0.4.0: amarillo puro sobre el fondo claro y rojo
    // puro sobre el oscuro no llegan a 4,5:1.
    assert!(contraste(Color32::YELLOW, Visuals::light().panel_fill) < CONTRASTE_MINIMO);
    assert!(contraste(Color32::RED, Visuals::dark().panel_fill) < CONTRASTE_MINIMO);
}

#[test]
fn los_estados_se_distinguen_entre_si() {
    for oscuro in [true, false] {
        for (i, a) in Tono::TODOS.iter().enumerate() {
            for b in &Tono::TODOS[i + 1..] {
                assert_ne!(color(*a, oscuro), color(*b, oscuro), "{a:?} y {b:?}");
            }
        }
    }
}

#[test]
fn cada_estado_tiene_su_tono() {
    let casos = [
        (EstadoDescarga::Inactivo, None),
        (
            EstadoDescarga::Descargando {
                actual: 1,
                total: 2,
            },
            Some(Tono::EnCurso),
        ),
        (
            EstadoDescarga::Deteniendo {
                actual: 1,
                total: 1,
            },
            Some(Tono::EnCurso),
        ),
        (EstadoDescarga::Completado, Some(Tono::Completado)),
        (EstadoDescarga::YaDescargado, Some(Tono::YaDescargado)),
        (EstadoDescarga::Cancelada, Some(Tono::Cancelada)),
        (
            EstadoDescarga::Fallido(crate::errores::Error::NadaQueDescargar.into()),
            Some(Tono::Error),
        ),
    ];
    for (estado, tono) in casos {
        assert_eq!(tono_del_estado(&estado), tono, "{estado:?}");
    }
}
