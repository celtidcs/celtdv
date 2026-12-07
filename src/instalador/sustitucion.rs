//! Sustitución transaccional de los binarios instalados.
//!
//! Un componente puede aportar varios binarios (ffmpeg aporta ffmpeg y
//! ffprobe). Se sustituyen todos o ninguno:
//! 1. Cada binario en uso se aparta con el sufijo [`SUFIJO_ANTERIOR`].
//! 2. Cada binario nuevo ocupa su sitio.
//! 3. Si un paso falla, se deshace lo hecho en orden inverso: se quitan los
//!    nuevos ya colocados y se devuelven los anteriores a su sitio.
//! 4. Si todo va bien, se borran los apartados.
//!
//! Las operaciones de disco pasan por [`SistemaDeArchivos`] para poder
//! probar los fallos con un sistema de archivos simulado.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::errores::{Error, Resultado};

/// Sufijo con el que se aparta un binario en uso mientras se sustituye.
pub const SUFIJO_ANTERIOR: &str = ".anterior";

/// Binario recién colocado y el binario al que sustituirá.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParNuevo {
    /// Binario nuevo, con el sufijo de nuevo.
    pub nuevo: PathBuf,
    /// Ruta definitiva, la del binario en uso.
    pub definitivo: PathBuf,
}

/// Operaciones de disco que necesita la sustitución.
pub trait SistemaDeArchivos {
    /// Renombra `de` a `a`, sustituyendo `a` si existe.
    fn renombrar(&self, de: &Path, a: &Path) -> io::Result<()>;
    /// Indica si existe el archivo.
    fn existe(&self, ruta: &Path) -> bool;
    /// Borra el archivo.
    fn borrar(&self, ruta: &Path) -> io::Result<()>;
}

/// El disco real.
pub struct DiscoReal;

impl SistemaDeArchivos for DiscoReal {
    fn renombrar(&self, de: &Path, a: &Path) -> io::Result<()> {
        fs::rename(de, a)
    }

    fn existe(&self, ruta: &Path) -> bool {
        ruta.is_file()
    }

    fn borrar(&self, ruta: &Path) -> io::Result<()> {
        fs::remove_file(ruta)
    }
}

/// Ruta con la que se aparta un binario en uso.
pub fn ruta_anterior(definitivo: &Path) -> PathBuf {
    let mut nombre = definitivo.as_os_str().to_os_string();
    nombre.push(SUFIJO_ANTERIOR);
    PathBuf::from(nombre)
}

/// Un paso ya hecho, para poder deshacerlo.
enum Paso {
    /// Se apartó el binario en uso de `definitivo` a `anterior`.
    Apartado {
        definitivo: PathBuf,
        anterior: PathBuf,
    },
    /// Se colocó el binario nuevo en `definitivo` (venía de `nuevo`).
    Colocado { nuevo: PathBuf, definitivo: PathBuf },
}

/// Sustituye todos los binarios de `pares` o ninguno.
///
/// # Errores
/// [`Error::Disco`] con la ruta del paso que falló. En ese caso los
/// binarios anteriores vuelven a su sitio y los nuevos quedan con su
/// sufijo, para que quien llama los borre.
pub fn sustituir(disco: &dyn SistemaDeArchivos, pares: &[ParNuevo]) -> Resultado<()> {
    let mut hechos = Vec::new();
    for par in pares {
        if let Err(error) = sustituir_uno(disco, par, &mut hechos) {
            deshacer(disco, hechos);
            return Err(error);
        }
    }
    for paso in hechos {
        if let Paso::Apartado { anterior, .. } = paso {
            // El apartado ya no hace falta. Si no se puede borrar, se
            // sobrescribirá en la próxima sustitución.
            let _ = disco.borrar(&anterior);
        }
    }
    Ok(())
}

fn sustituir_uno(
    disco: &dyn SistemaDeArchivos,
    par: &ParNuevo,
    hechos: &mut Vec<Paso>,
) -> Resultado<()> {
    if disco.existe(&par.definitivo) {
        let anterior = ruta_anterior(&par.definitivo);
        disco
            .renombrar(&par.definitivo, &anterior)
            .map_err(|origen| Error::Disco {
                ruta: anterior.clone(),
                origen,
            })?;
        hechos.push(Paso::Apartado {
            definitivo: par.definitivo.clone(),
            anterior,
        });
    }
    disco
        .renombrar(&par.nuevo, &par.definitivo)
        .map_err(|origen| Error::Disco {
            ruta: par.definitivo.clone(),
            origen,
        })?;
    hechos.push(Paso::Colocado {
        nuevo: par.nuevo.clone(),
        definitivo: par.definitivo.clone(),
    });
    Ok(())
}

/// Deshace los pasos en orden inverso. Es la recuperación de un fallo: lo
/// que no se pueda deshacer no tiene a quién informar mejor que el error
/// original, que ya se devuelve.
fn deshacer(disco: &dyn SistemaDeArchivos, hechos: Vec<Paso>) {
    for paso in hechos.into_iter().rev() {
        let _ = match paso {
            Paso::Colocado { nuevo, definitivo } => disco.renombrar(&definitivo, &nuevo),
            Paso::Apartado {
                definitivo,
                anterior,
            } => disco.renombrar(&anterior, &definitivo),
        };
    }
}

#[cfg(test)]
mod pruebas;
