//! Pruebas de `huella`.

use super::*;

/// Huella sha256 de «abc», del ejemplo de FIPS 180-2, apéndice B.1.
const HUELLA_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn calcula_la_huella_de_abc() {
    let mut escritor = EscritorConHuella::nuevo(Vec::new());
    assert!(escritor.write_all(b"abc").is_ok());
    let Ok(huella) = escritor.terminar() else {
        panic!("no debería fallar");
    };
    assert_eq!(huella, HUELLA_ABC);
}

#[test]
fn coincide_compara_con_la_esperada() {
    let Ok(esperada) = HuellaSha256::try_from(HUELLA_ABC.to_string()) else {
        panic!("huella válida");
    };
    assert!(coincide(&esperada, HUELLA_ABC));
    assert!(!coincide(&esperada, &"0".repeat(64)));
}
