//! El reloj del programa, en un solo sitio e inyectable.
//!
//! El instalador, el historial y el registro necesitan la hora en segundos
//! Unix. Se lee aquí y se pasa como [`Reloj`] a quien decide, para que las
//! pruebas usen un reloj fijo y no el real.

use std::time::{SystemTime, UNIX_EPOCH};

/// Fuente de la hora actual.
pub trait Reloj {
    /// Segundos Unix actuales (UTC).
    fn segundos_unix(&self) -> u64;
}

/// El reloj del sistema.
#[derive(Debug, Clone, Copy, Default)]
pub struct RelojDelSistema;

impl Reloj for RelojDelSistema {
    fn segundos_unix(&self) -> u64 {
        segundos_unix_ahora()
    }
}

/// Un reloj parado en unos segundos dados, para las pruebas.
#[derive(Debug, Clone, Copy)]
pub struct RelojFijo(pub u64);

impl Reloj for RelojFijo {
    fn segundos_unix(&self) -> u64 {
        self.0
    }
}

/// Segundos Unix actuales del reloj del sistema. Un reloj anterior a 1970
/// cuenta como 0, lo que solo hace que se compruebe antes de tiempo.
#[must_use]
pub fn segundos_unix_ahora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod pruebas;
