//! Estado de la descarga en curso y sus transiciones.
//!
//! Lógica de dominio, sin interfaz ni procesos: la interfaz consulta el
//! estado y pide las transiciones; el hilo de trabajo comunica el final
//! con un [`FinDescarga`].
//!
//! ```text
//! Inactivo, Completado, Cancelada o Fallido ──iniciar──▶ Descargando
//! Descargando ──avanzar──▶ Descargando (otro vídeo de la lista)
//! Descargando ──pedir_detener o detener──▶ Deteniendo
//! Descargando o Deteniendo ──terminar──▶ Completado, Cancelada o Fallido
//! sin descarga en curso ──rechazar──▶ Fallido (no se pudo empezar)
//! ```
//!
//! Invariante: en `Descargando` y `Deteniendo`, `1 <= actual <= total`.

use crate::errores::{Error, Resultado};

/// Estado visible de la descarga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoDescarga {
    /// Sin descarga.
    Inactivo,
    /// Descargando el vídeo `actual` de `total`.
    Descargando { actual: usize, total: usize },
    /// El usuario pidió detener y se espera a que termine el proceso.
    Deteniendo { actual: usize, total: usize },
    /// Terminó bien.
    Completado,
    /// La detuvo el usuario.
    Cancelada,
    /// Falló, con su texto.
    Fallido(String),
}

/// Cómo terminó el trabajo de descarga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinDescarga {
    /// Todos los vídeos se descargaron.
    Completada,
    /// El usuario la detuvo.
    Cancelada,
    /// Falló, con su texto.
    Fallida(String),
}

/// Lo que se puede detener: el proceso de la descarga en curso.
pub trait Detenible {
    /// Detiene el proceso y sus hijos.
    ///
    /// # Errores
    /// Si no se puede lanzar la orden de detención del sistema.
    fn detener(&self) -> Resultado<()>;
}

/// Lo que dice si se pidió detener: el control del proceso de la descarga
/// en curso.
pub trait Cancelable {
    /// Indica si se pidió detener.
    fn fue_cancelado(&self) -> bool;
}

/// La descarga de la aplicación. Solo cambia con sus métodos, que
/// conservan la invariante del módulo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descarga {
    estado: EstadoDescarga,
}

impl Default for Descarga {
    fn default() -> Self {
        Self {
            estado: EstadoDescarga::Inactivo,
        }
    }
}

impl Descarga {
    /// Estado actual.
    pub fn estado(&self) -> &EstadoDescarga {
        &self.estado
    }

    /// Hay una descarga en marcha (también mientras se detiene).
    pub fn en_curso(&self) -> bool {
        matches!(
            self.estado,
            EstadoDescarga::Descargando { .. } | EstadoDescarga::Deteniendo { .. }
        )
    }

    /// Se puede pulsar «Detener».
    pub fn se_puede_detener(&self) -> bool {
        matches!(self.estado, EstadoDescarga::Descargando { .. })
    }

    /// Empieza una descarga de `total` vídeos.
    ///
    /// # Errores
    /// [`Error::DescargaEnCurso`] si ya hay una en marcha y
    /// [`Error::NadaQueDescargar`] si `total` es cero. El estado no cambia.
    pub fn iniciar(&mut self, total: usize) -> Resultado<()> {
        if self.en_curso() {
            return Err(Error::DescargaEnCurso);
        }
        if total == 0 {
            return Err(Error::NadaQueDescargar);
        }
        self.estado = EstadoDescarga::Descargando { actual: 1, total };
        Ok(())
    }

    /// Pasa al vídeo `actual` de la lista. Devuelve `false` y no cambia nada
    /// si no hay descarga en curso o `actual` está fuera de `1..=total`.
    pub fn avanzar(&mut self, actual: usize) -> bool {
        match &mut self.estado {
            EstadoDescarga::Descargando {
                actual: vigente,
                total,
            }
            | EstadoDescarga::Deteniendo {
                actual: vigente,
                total,
            } if (1..=*total).contains(&actual) => {
                *vigente = actual;
                true
            }
            _ => false,
        }
    }

    /// Pide detener. Devuelve `true` si hay que detener el proceso (solo
    /// desde `Descargando`); en cualquier otro estado no cambia nada.
    pub fn pedir_detener(&mut self) -> bool {
        match self.estado {
            EstadoDescarga::Descargando { actual, total } => {
                self.estado = EstadoDescarga::Deteniendo { actual, total };
                true
            }
            _ => false,
        }
    }

    /// Detener completo: pide detener y, si procede, detiene el proceso con
    /// `control`. Sin descarga que detener no hace nada.
    ///
    /// # Errores
    /// El de [`Detenible::detener`]; el estado queda en `Deteniendo`.
    pub fn detener(&mut self, control: Option<&dyn Detenible>) -> Resultado<()> {
        if !self.pedir_detener() {
            return Ok(());
        }
        match control {
            Some(control) => control.detener(),
            None => Ok(()),
        }
    }

    /// Registra el final del trabajo. Devuelve `false` y no cambia nada si
    /// no había descarga en curso (un aviso tardío o repetido).
    pub fn terminar(&mut self, fin: FinDescarga) -> bool {
        if !self.en_curso() {
            return false;
        }
        self.estado = match fin {
            FinDescarga::Completada => EstadoDescarga::Completado,
            FinDescarga::Cancelada => EstadoDescarga::Cancelada,
            FinDescarga::Fallida(texto) => EstadoDescarga::Fallido(texto),
        };
        true
    }

    /// La descarga no pudo empezar (por ejemplo, una carpeta no válida).
    /// Devuelve `false` y no cambia nada si hay una en curso.
    pub fn rechazar(&mut self, texto: String) -> bool {
        if self.en_curso() {
            return false;
        }
        self.estado = EstadoDescarga::Fallido(texto);
        true
    }
}

/// Final de una lista de `total` vídeos de los que fallaron `fallidos`,
/// con el texto del último fallo. `texto_lista` compone el resumen cuando
/// falla alguno de varios.
pub fn fin_de_lista(
    total: usize,
    fallidos: usize,
    ultimo_error: Option<String>,
    texto_lista: impl Fn(usize, usize) -> String,
) -> FinDescarga {
    match (fallidos, ultimo_error) {
        (0, _) | (_, None) => FinDescarga::Completada,
        (1, Some(e)) if total == 1 => FinDescarga::Fallida(e),
        (n, Some(_)) => FinDescarga::Fallida(texto_lista(n, total)),
    }
}

#[cfg(test)]
mod pruebas;
