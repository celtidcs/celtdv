//! Pruebas de `error`.

use super::*;

#[test]
fn los_pasos_van_del_mas_externo_al_detalle() {
    let error = ErrorDeTarea::nuevo("falta x")
        .en("comprobar")
        .en("probar-paquete");
    assert_eq!(error.to_string(), "probar-paquete: comprobar: falta x");
}

#[test]
fn un_resultado_con_error_recibe_su_paso() {
    let resultado: Result<(), ErrorDeTarea> = Err("roto".into());
    assert_eq!(
        resultado.en("comprimir").map_err(|e| e.to_string()),
        Err("comprimir: roto".to_string())
    );
    let bien: Result<u8, ErrorDeTarea> = Ok(1);
    assert_eq!(bien.en("comprimir"), Ok(1));
}

#[test]
fn el_error_de_disco_lleva_la_ruta() {
    let error = ErrorDeTarea::disco(Path::new("a/b"), &io::Error::other("lleno"));
    assert!(error.to_string().starts_with("a/b: "), "{error}");
    assert!(error.to_string().ends_with("lleno"), "{error}");
}
