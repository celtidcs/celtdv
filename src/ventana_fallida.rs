//! Aviso cuando la ventana no se puede abrir, por ejemplo porque el equipo
//! no ofrece OpenGL 2.0, que necesita el dibujo de eframe con glow.
//!
//! El programa de Windows no tiene consola, así que el error se anota en
//! el registro de errores y se muestra en un diálogo del sistema.

use std::path::Path;

use crate::{registro, textos};

/// Origen de la línea del registro.
const ORIGEN_VENTANA: &str = "ventana";

/// Anota el fallo en el registro, si se conoce su carpeta, y lo muestra con
/// `mostrar(título, texto)`.
pub fn avisar(detalle: &str, carpeta_registro: Option<&Path>, mostrar: &mut dyn FnMut(&str, &str)) {
    let texto = textos::fallo_de_la_ventana(detalle);
    if let Some(carpeta) = carpeta_registro {
        registro::anotar_aviso(carpeta, ORIGEN_VENTANA, &texto);
    }
    mostrar(textos::TITULO_FALLO_DE_VENTANA, &texto);
}

/// Diálogo de error del sistema (MessageBox en Windows; en Linux, el de
/// rfd), con un solo botón.
pub fn dialogo_nativo(titulo: &str, texto: &str) {
    // El resultado solo dice qué botón se pulsó; solo hay uno.
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(titulo)
        .set_description(texto)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(test)]
mod pruebas;
