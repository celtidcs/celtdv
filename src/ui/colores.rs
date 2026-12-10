//! Colores de la ventana: los de cada estado, en el tema en uso, y las
//! etiquetas de error.

use eframe::egui;

use crate::colores_de_estado::{self, Tono};

/// Cómo se ajusta al ancho un texto de error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Recorte {
    /// Se parte en varias líneas.
    Partir,
    /// Se recorta con «…» y se ve entero al pasar el ratón.
    Recortar,
}

/// Color de `tono` en el tema de `ui`.
pub(super) fn color(ui: &egui::Ui, tono: Tono) -> egui::Color32 {
    colores_de_estado::color(tono, ui.visuals().dark_mode)
}

/// Etiqueta con `texto` en el color de `tono`, ajustada según `recorte`.
pub(super) fn etiqueta_de_color(ui: &mut egui::Ui, texto: &str, tono: Tono, recorte: Recorte) {
    let etiqueta = egui::Label::new(egui::RichText::new(texto).color(color(ui, tono)));
    match recorte {
        Recorte::Partir => {
            ui.add(etiqueta.wrap());
        }
        Recorte::Recortar => {
            ui.add(etiqueta.truncate()).on_hover_text(texto);
        }
    }
}

/// Etiqueta de un error, partida en varias líneas.
pub(super) fn etiqueta_de_error(ui: &mut egui::Ui, texto: &str) {
    etiqueta_de_color(ui, texto, Tono::Error, Recorte::Partir);
}
