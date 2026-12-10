//! Error de una tarea de xtask: qué falló y en qué paso.

use std::fmt;
use std::io;
use std::path::Path;

/// Error de una tarea, con los pasos en que ocurrió (del más externo al
/// más interno) y el detalle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorDeTarea {
    pasos: Vec<&'static str>,
    detalle: String,
}

impl ErrorDeTarea {
    /// Error con su detalle, sin paso todavía.
    #[must_use]
    pub fn nuevo(detalle: impl Into<String>) -> Self {
        Self {
            pasos: Vec::new(),
            detalle: detalle.into(),
        }
    }

    /// Añade el paso en que ocurrió, por fuera de los que ya tenía.
    #[must_use]
    pub fn en(mut self, paso: &'static str) -> Self {
        self.pasos.insert(0, paso);
        self
    }

    /// Error de disco con la ruta afectada.
    #[must_use]
    pub fn disco(ruta: &Path, error: &io::Error) -> Self {
        Self::nuevo(format!("{}: {error}", ruta.display()))
    }
}

impl fmt::Display for ErrorDeTarea {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for paso in &self.pasos {
            write!(f, "{paso}: ")?;
        }
        f.write_str(&self.detalle)
    }
}

impl From<String> for ErrorDeTarea {
    fn from(detalle: String) -> Self {
        Self::nuevo(detalle)
    }
}

impl From<&str> for ErrorDeTarea {
    fn from(detalle: &str) -> Self {
        Self::nuevo(detalle)
    }
}

/// Añade un paso al error de un resultado.
pub trait EnPaso<T> {
    /// Si es un error, le añade `paso`.
    ///
    /// # Errores
    /// El mismo error, con el paso añadido.
    fn en(self, paso: &'static str) -> Result<T, ErrorDeTarea>;
}

impl<T> EnPaso<T> for Result<T, ErrorDeTarea> {
    fn en(self, paso: &'static str) -> Result<T, ErrorDeTarea> {
        self.map_err(|e| e.en(paso))
    }
}

#[cfg(test)]
#[path = "error/pruebas.rs"]
mod pruebas;
