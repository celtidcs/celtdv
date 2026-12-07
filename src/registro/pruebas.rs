//! Pruebas de `registro`.

use super::*;
use crate::errores::Error;
use std::io;

#[test]
fn la_linea_incluye_fecha_origen_y_causa() {
    let error = Error::Disco {
        ruta: PathBuf::from("x"),
        origen: io::Error::new(io::ErrorKind::PermissionDenied, "denegado"),
    };
    let linea = componer_linea(42, "instalador", &error);
    assert!(linea.starts_with("42 [instalador] "));
    assert!(linea.ends_with(" <- denegado"));
}
