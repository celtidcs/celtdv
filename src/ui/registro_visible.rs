//! Registro de líneas con tope que se ve en la ventana.

use std::collections::VecDeque;

use eframe::egui;

/// Líneas máximas que se conservan en cada registro visible, para que una
/// descarga larga no haga crecer la memoria sin límite.
pub(super) const LINEAS_MAXIMAS_REGISTRO: usize = 2000;

/// Registro de líneas con tope: al llegar al tope se pierde la más antigua.
#[derive(Default)]
pub struct Registro(VecDeque<String>);

impl Registro {
    pub(super) fn anotar(&mut self, linea: String) {
        if self.0.len() >= LINEAS_MAXIMAS_REGISTRO {
            self.0.pop_front();
        }
        self.0.push_back(linea);
    }

    pub(super) fn vaciar(&mut self) {
        self.0.clear();
    }

    pub(super) fn mostrar(&self, ui: &mut egui::Ui, altura: f32, id: &str) {
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(altura)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                // Las líneas largas, como las rutas, se parten dentro del
                // ancho de la ventana.
                for linea in &self.0 {
                    ui.add(egui::Label::new(egui::RichText::new(linea).monospace()).wrap());
                }
            });
    }

    /// Líneas guardadas, de la más antigua a la más reciente.
    pub fn lineas(&self) -> impl DoubleEndedIterator<Item = &String> {
        self.0.iter()
    }

    /// Si no hay ninguna línea.
    #[must_use]
    pub fn esta_vacio(&self) -> bool {
        self.0.is_empty()
    }
}
