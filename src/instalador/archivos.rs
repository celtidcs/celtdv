//! Utilidades de archivo del instalador: permisos de ejecución y borrados.

use std::fs;
use std::io;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

use crate::errores::{Error, Resultado};

use super::sustitucion::ParNuevo;

/// Permisos Unix de los binarios instalados: lectura y ejecución para
/// todos y escritura solo para el propietario (rwxr-xr-x).
#[cfg(unix)]
const MODO_EJECUTABLE: u32 = 0o755;

/// Da permisos de ejecución en Unix; en Windows no hace nada.
#[cfg(unix)]
pub(super) fn marcar_ejecutable(ruta: &Path) -> Resultado<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(ruta, fs::Permissions::from_mode(MODO_EJECUTABLE)).map_err(|origen| {
        Error::Disco {
            ruta: ruta.to_path_buf(),
            origen,
        }
    })
}

/// Da permisos de ejecución en Unix; en Windows no hace nada.
#[cfg(not(unix))]
pub(super) fn marcar_ejecutable(_ruta: &Path) -> Resultado<()> {
    Ok(())
}

/// Borra los binarios nuevos que no llegaron a sustituir a los anteriores.
/// Es limpieza de algo que ya ha fallado: si un borrado falla, se ignora y
/// el archivo se sobrescribirá en el próximo intento.
pub(super) fn borrar_nuevos(pares: &[ParNuevo]) {
    for par in pares {
        let _ = borrar_si_existe(&par.nuevo);
    }
}

/// Junta el resultado de una operación con el de la limpieza que la sigue.
///
/// El error de la operación manda: si también falla la limpieza, se
/// devuelve el de la operación, que es el que explica lo ocurrido (una
/// huella que no coincide no se esconde tras un fallo al borrar). Si la
/// operación fue bien y la limpieza no, se deshace lo hecho con `deshacer`
/// y se devuelve el error de la limpieza.
pub(super) fn tras_limpiar<T>(
    resultado: Resultado<T>,
    limpieza: Resultado<()>,
    deshacer: impl FnOnce(&T),
) -> Resultado<T> {
    match (resultado, limpieza) {
        (Err(error), _) => Err(error),
        (Ok(hecho), Err(error)) => {
            deshacer(&hecho);
            Err(error)
        }
        (Ok(hecho), Ok(())) => Ok(hecho),
    }
}

/// Borra un archivo si existe.
pub(super) fn borrar_si_existe(ruta: &Path) -> Resultado<()> {
    match fs::remove_file(ruta) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(origen) => Err(Error::Disco {
            ruta: ruta.to_path_buf(),
            origen,
        }),
    }
}

#[cfg(test)]
#[path = "archivos/pruebas.rs"]
mod pruebas;
