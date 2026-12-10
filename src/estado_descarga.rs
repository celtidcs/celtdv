//! Estado de la descarga en curso y sus transiciones.
//!
//! Lógica de dominio, sin interfaz ni procesos: la interfaz consulta el
//! estado y pide las transiciones; el hilo de trabajo comunica el final
//! con un [`FinDescarga`].
//!
//! ```text
//! Inactivo o terminada ──iniciar──▶ Descargando
//! Descargando ──avanzar──▶ Descargando (otro vídeo de la lista)
//! Descargando ──pedir_detener o detener──▶ Deteniendo
//! Descargando o Deteniendo ──terminar──▶ Completado, YaDescargado,
//!                                         Cancelada o Fallido
//! sin descarga en curso ──rechazar──▶ Fallido (no se pudo empezar)
//! ```
//!
//! Invariante: en `Descargando` y `Deteniendo`, `1 <= actual <= total`.

use std::sync::Arc;

use crate::errores::{Error, Resultado};

/// Por qué falló una descarga. Conserva el error tipado; el texto lo
/// compone la interfaz con [`crate::textos`].
#[derive(Debug, Clone)]
pub enum MotivoDelFallo {
    /// No pudo empezar, o falló su único vídeo.
    Error(Arc<Error>),
    /// Fallaron `fallidos` de los `total` vídeos de una lista; `ultimo` es
    /// el último error.
    Lista {
        fallidos: usize,
        total: usize,
        ultimo: Arc<Error>,
    },
}

impl From<Error> for MotivoDelFallo {
    fn from(error: Error) -> Self {
        Self::Error(Arc::new(error))
    }
}

/// Dos motivos son iguales si son del mismo tipo, con los mismos números y
/// el mismo texto de error ([`Error`] no es comparable porque
/// [`std::io::Error`] no lo es).
impl PartialEq for MotivoDelFallo {
    fn eq(&self, otro: &Self) -> bool {
        match (self, otro) {
            (Self::Error(a), Self::Error(b)) => a.to_string() == b.to_string(),
            (
                Self::Lista {
                    fallidos: f1,
                    total: t1,
                    ultimo: u1,
                },
                Self::Lista {
                    fallidos: f2,
                    total: t2,
                    ultimo: u2,
                },
            ) => f1 == f2 && t1 == t2 && u1.to_string() == u2.to_string(),
            _ => false,
        }
    }
}

impl Eq for MotivoDelFallo {}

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
    /// Todo lo pedido ya estaba descargado: no se descargó nada.
    YaDescargado,
    /// La detuvo el usuario.
    Cancelada,
    /// Falló, con su motivo.
    Fallido(MotivoDelFallo),
}

/// Cómo terminó el trabajo de descarga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinDescarga {
    /// Todos los vídeos se descargaron.
    Completada,
    /// Todos los vídeos ya estaban descargados: no se descargó ninguno.
    YaDescargada,
    /// El usuario la detuvo.
    Cancelada,
    /// Falló, con su motivo.
    Fallida(MotivoDelFallo),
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
            FinDescarga::YaDescargada => EstadoDescarga::YaDescargado,
            FinDescarga::Cancelada => EstadoDescarga::Cancelada,
            FinDescarga::Fallida(motivo) => EstadoDescarga::Fallido(motivo),
        };
        true
    }

    /// Olvida cómo terminó la descarga anterior (vuelve a `Inactivo`), para
    /// que su mensaje no siga junto a Descargar cuando se empieza otra cosa.
    /// Devuelve si había un final que olvidar; con una descarga en curso, o
    /// sin ninguna anterior, devuelve `false` y no cambia nada.
    pub fn olvidar_el_final(&mut self) -> bool {
        if self.en_curso() || self.estado == EstadoDescarga::Inactivo {
            return false;
        }
        self.estado = EstadoDescarga::Inactivo;
        true
    }

    /// La descarga no pudo empezar (por ejemplo, una carpeta no válida).
    /// Devuelve `false` y no cambia nada si hay una en curso.
    pub fn rechazar(&mut self, error: Error) -> bool {
        if self.en_curso() {
            return false;
        }
        self.estado = EstadoDescarga::Fallido(error.into());
        true
    }
}

/// Cuántos vídeos de una lista terminaron de cada forma, sin contar los
/// cancelados (una cancelación corta la lista antes de resumirla).
#[derive(Debug, Clone, Default)]
pub struct RecuentoDeLista {
    /// Vídeos de la lista.
    pub total: usize,
    /// Vídeos que ya estaban descargados.
    pub ya_descargados: usize,
    /// Vídeos que fallaron.
    pub fallidos: usize,
    /// Último fallo.
    pub ultimo_error: Option<Arc<Error>>,
}

/// Final de una lista según su recuento. Sin fallos, es «ya descargada»
/// solo si todos los vídeos, y al menos uno, ya lo estaban; si se descargó
/// alguno, es «completada». Si falla alguno de varios, el motivo lo cuenta.
pub fn fin_de_lista(recuento: RecuentoDeLista) -> FinDescarga {
    let RecuentoDeLista {
        total,
        ya_descargados,
        fallidos,
        ultimo_error,
    } = recuento;
    match (fallidos, ultimo_error) {
        (0, _) | (_, None) if total > 0 && ya_descargados == total => FinDescarga::YaDescargada,
        (0, _) | (_, None) => FinDescarga::Completada,
        (1, Some(e)) if total == 1 => FinDescarga::Fallida(MotivoDelFallo::Error(e)),
        (fallidos, Some(ultimo)) => FinDescarga::Fallida(MotivoDelFallo::Lista {
            fallidos,
            total,
            ultimo,
        }),
    }
}

#[cfg(test)]
mod pruebas;
