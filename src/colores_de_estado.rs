//! Colores de los estados de la descarga, legibles en el tema claro y en el
//! oscuro.
//!
//! Cada color tiene, con el fondo de los paneles de egui de su tema, un
//! contraste de al menos [`CONTRASTE_MINIMO`], el mínimo de WCAG 2.1 para
//! el texto normal (criterio 1.4.3,
//! <https://www.w3.org/TR/WCAG21/#contrast-minimum>). El contraste se calcula
//! con la luminancia relativa de WCAG 2.1
//! (<https://www.w3.org/TR/WCAG21/#dfn-relative-luminance> y
//! <https://www.w3.org/TR/WCAG21/#dfn-contrast-ratio>).
//!
//! Lógica pura.

use eframe::egui::Color32;

use crate::estado_descarga::EstadoDescarga;

/// Contraste mínimo del texto normal (WCAG 2.1, criterio 1.4.3, nivel AA).
pub const CONTRASTE_MINIMO: f64 = 4.5;

/// Estados de la descarga que se muestran en color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tono {
    /// Descargando o deteniendo.
    EnCurso,
    /// La detuvo el usuario.
    Cancelada,
    /// Falló.
    Error,
    /// Terminó bien.
    Completado,
    /// El archivo ya estaba descargado.
    YaDescargado,
}

impl Tono {
    /// Todos los tonos.
    pub const TODOS: [Tono; 5] = [
        Tono::EnCurso,
        Tono::Cancelada,
        Tono::Error,
        Tono::Completado,
        Tono::YaDescargado,
    ];
}

/// Colores del tema oscuro (fondo gris 27 de egui): tonos claros.
const EN_CURSO_OSCURO: Color32 = Color32::from_rgb(255, 210, 60);
const CANCELADA_OSCURO: Color32 = Color32::from_rgb(255, 160, 60);
const ERROR_OSCURO: Color32 = Color32::from_rgb(255, 110, 110);
const COMPLETADO_OSCURO: Color32 = Color32::from_rgb(90, 220, 90);
const YA_DESCARGADO_OSCURO: Color32 = Color32::from_rgb(120, 180, 255);

/// Colores del tema claro (fondo gris 248 de egui): tonos oscuros.
const EN_CURSO_CLARO: Color32 = Color32::from_rgb(140, 85, 0);
const CANCELADA_CLARO: Color32 = Color32::from_rgb(170, 60, 0);
const ERROR_CLARO: Color32 = Color32::from_rgb(180, 0, 0);
const COMPLETADO_CLARO: Color32 = Color32::from_rgb(0, 110, 0);
const YA_DESCARGADO_CLARO: Color32 = Color32::from_rgb(0, 90, 180);

/// Color del tono en el tema oscuro (`oscuro`) o en el claro.
#[must_use]
pub fn color(tono: Tono, oscuro: bool) -> Color32 {
    match (tono, oscuro) {
        (Tono::EnCurso, true) => EN_CURSO_OSCURO,
        (Tono::Cancelada, true) => CANCELADA_OSCURO,
        (Tono::Error, true) => ERROR_OSCURO,
        (Tono::Completado, true) => COMPLETADO_OSCURO,
        (Tono::YaDescargado, true) => YA_DESCARGADO_OSCURO,
        (Tono::EnCurso, false) => EN_CURSO_CLARO,
        (Tono::Cancelada, false) => CANCELADA_CLARO,
        (Tono::Error, false) => ERROR_CLARO,
        (Tono::Completado, false) => COMPLETADO_CLARO,
        (Tono::YaDescargado, false) => YA_DESCARGADO_CLARO,
    }
}

/// Tono con que se muestra un estado de la descarga; el reposo no se
/// muestra.
#[must_use]
pub fn tono_del_estado(estado: &EstadoDescarga) -> Option<Tono> {
    match estado {
        EstadoDescarga::Inactivo => None,
        EstadoDescarga::Descargando { .. } | EstadoDescarga::Deteniendo { .. } => {
            Some(Tono::EnCurso)
        }
        EstadoDescarga::Completado => Some(Tono::Completado),
        EstadoDescarga::YaDescargado => Some(Tono::YaDescargado),
        EstadoDescarga::Cancelada => Some(Tono::Cancelada),
        EstadoDescarga::Fallido(_) => Some(Tono::Error),
    }
}

/// Valor máximo de un canal de color de 8 bits.
const MAXIMO_DEL_CANAL: f64 = 255.0;

/// Constantes de la conversión de un canal sRGB a lineal (WCAG 2.1,
/// «relative luminance»).
const UMBRAL_LINEAL: f64 = 0.039_28;
const DIVISOR_LINEAL: f64 = 12.92;
const DESPLAZAMIENTO: f64 = 0.055;
const ESCALA: f64 = 1.055;
const EXPONENTE: f64 = 2.4;

/// Pesos de rojo, verde y azul en la luminancia (WCAG 2.1).
const PESO_ROJO: f64 = 0.2126;
const PESO_VERDE: f64 = 0.7152;
const PESO_AZUL: f64 = 0.0722;

/// Término que se suma a cada luminancia en la razón de contraste.
const LUZ_AMBIENTE: f64 = 0.05;

/// Canal sRGB de 8 bits en valor lineal.
fn lineal(canal: u8) -> f64 {
    let c = f64::from(canal) / MAXIMO_DEL_CANAL;
    if c <= UMBRAL_LINEAL {
        c / DIVISOR_LINEAL
    } else {
        ((c + DESPLAZAMIENTO) / ESCALA).powf(EXPONENTE)
    }
}

/// Luminancia relativa de un color opaco, entre 0 (negro) y 1 (blanco).
#[must_use]
pub fn luminancia(color: Color32) -> f64 {
    PESO_ROJO * lineal(color.r()) + PESO_VERDE * lineal(color.g()) + PESO_AZUL * lineal(color.b())
}

/// Razón de contraste entre dos colores opacos, de 1 a 21; no depende del
/// orden.
#[must_use]
pub fn contraste(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminancia(a), luminancia(b));
    let (clara, oscura) = if la >= lb { (la, lb) } else { (lb, la) };
    (clara + LUZ_AMBIENTE) / (oscura + LUZ_AMBIENTE)
}

#[cfg(test)]
mod pruebas;
