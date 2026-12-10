//! Pruebas de `archivos`.

use std::cell::Cell;
use std::io;

use super::*;

fn fallo_al_borrar() -> Error {
    Error::Disco {
        ruta: PathBuf::from("paquete"),
        origen: io::Error::other("no se puede borrar"),
    }
}

fn huella_distinta() -> Error {
    Error::HuellaNoCoincide {
        archivo: PathBuf::from("paquete"),
        esperada: "a".repeat(64),
        obtenida: "b".repeat(64),
    }
}

#[test]
fn si_fallan_la_operacion_y_la_limpieza_manda_el_error_de_la_operacion() {
    let deshecho = Cell::new(false);
    let resultado: Resultado<()> =
        tras_limpiar(Err(huella_distinta()), Err(fallo_al_borrar()), |()| {
            deshecho.set(true);
        });
    assert!(matches!(resultado, Err(Error::HuellaNoCoincide { .. })));
    assert!(!deshecho.get(), "no hay nada hecho que deshacer");
}

#[test]
fn si_solo_falla_la_limpieza_se_deshace_lo_hecho_y_se_devuelve_su_error() {
    let deshecho = Cell::new(0);
    let resultado = tras_limpiar(Ok(7), Err(fallo_al_borrar()), |hecho| deshecho.set(*hecho));
    assert!(matches!(resultado, Err(Error::Disco { .. })));
    assert_eq!(deshecho.get(), 7);
}

#[test]
fn si_todo_va_bien_queda_el_resultado() {
    let resultado = tras_limpiar(Ok(7), Ok(()), |_| panic!("no hay que deshacer"));
    assert!(matches!(resultado, Ok(7)));
}
