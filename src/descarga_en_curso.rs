//! La descarga de la interfaz junto con el control de su proceso.
//!
//! Lógica de dominio, sin interfaz ni procesos. [`Descarga`] decide las
//! transiciones del estado; este módulo guarda, mientras dura la descarga,
//! el control del proceso que la ejecuta, para que «Detener» detenga
//! siempre ese proceso y no dependa de que la interfaz se lo pase.
//!
//! Invariante: hay control si y solo si hay una descarga en curso
//! (`Descargando` o `Deteniendo`), y es el mismo que recibió el hilo de
//! trabajo al iniciarla.

use std::sync::Arc;

use crate::errores::{Error, Resultado};
use crate::estado_descarga::{Descarga, Detenible, EstadoDescarga, FinDescarga};

/// Descarga con el control del proceso que la ejecuta. Solo cambia con sus
/// métodos, que conservan la invariante del módulo.
#[derive(Debug)]
pub struct DescargaEnCurso<C> {
    descarga: Descarga,
    control: Option<Arc<C>>,
}

impl<C> Default for DescargaEnCurso<C> {
    fn default() -> Self {
        Self {
            descarga: Descarga::default(),
            control: None,
        }
    }
}

impl<C: Detenible> DescargaEnCurso<C> {
    /// Estado visible.
    pub fn estado(&self) -> &EstadoDescarga {
        self.descarga.estado()
    }

    /// Hay una descarga en marcha (también mientras se detiene).
    pub fn en_curso(&self) -> bool {
        self.descarga.en_curso()
    }

    /// Se puede pulsar «Detener».
    pub fn se_puede_detener(&self) -> bool {
        self.descarga.se_puede_detener()
    }

    /// Empieza una descarga de `total` vídeos ejecutada con `control`, que
    /// se guarda hasta que termine. Devuelve el mismo control, para el hilo
    /// de trabajo.
    ///
    /// # Errores
    /// Los de [`Descarga::iniciar`]; entonces no cambia nada y el control
    /// no se guarda.
    pub fn iniciar(&mut self, total: usize, control: Arc<C>) -> Resultado<Arc<C>> {
        self.descarga.iniciar(total)?;
        self.control = Some(Arc::clone(&control));
        Ok(control)
    }

    /// Pasa al vídeo `actual` de la lista (ver [`Descarga::avanzar`]).
    pub fn avanzar(&mut self, actual: usize) -> bool {
        self.descarga.avanzar(actual)
    }

    /// Detiene la descarga en curso con el control con el que se inició.
    /// Sin descarga que detener no hace nada.
    ///
    /// # Errores
    /// El de [`Detenible::detener`]; el estado queda en `Deteniendo`.
    pub fn detener(&mut self) -> Resultado<()> {
        let control = self.control.as_deref().map(|c| c as &dyn Detenible);
        self.descarga.detener(control)
    }

    /// Pide detener (ver [`Descarga::pedir_detener`]) y devuelve el control
    /// que hay que detener, para hacerlo fuera del hilo de la interfaz.
    /// Sin descarga que detener devuelve `None` y no cambia nada.
    pub fn pedir_detener(&mut self) -> Option<Arc<C>> {
        if self.descarga.pedir_detener() {
            self.control.clone()
        } else {
            None
        }
    }

    /// Registra el final del trabajo y suelta el control (ver
    /// [`Descarga::terminar`]).
    pub fn terminar(&mut self, fin: FinDescarga) -> bool {
        let terminada = self.descarga.terminar(fin);
        if terminada {
            self.control = None;
        }
        terminada
    }

    /// Olvida el final de la anterior (ver [`Descarga::olvidar_el_final`]).
    pub fn olvidar_el_final(&mut self) -> bool {
        self.descarga.olvidar_el_final()
    }

    /// La descarga no pudo empezar (ver [`Descarga::rechazar`]).
    pub fn rechazar(&mut self, error: Error) -> bool {
        self.descarga.rechazar(error)
    }
}

#[cfg(test)]
mod pruebas;
