//! Pruebas de `icono`.

use super::*;

#[test]
fn el_ico_guardado_coincide_con_su_fuente() {
    let guardado = include_bytes!("../../recursos/celtdv.ico");
    assert!(
        guardado.as_slice() == ico().as_slice(),
        "recursos/celtdv.ico no coincide con src/icono.rs: regenéralo con «cargo xtask icono»"
    );
}

#[test]
fn las_esquinas_son_transparentes_y_el_centro_opaco() {
    let p = rgba(32);
    assert_eq!(p[3], 0, "esquina superior izquierda");
    let centro = ((16 * 32 + 16) * 4) as usize;
    assert_eq!(p[centro + 3], 255);
    assert_eq!(
        &p[centro..centro + 3],
        &[255, 255, 255],
        "la flecha es blanca"
    );
}

#[test]
fn el_ico_declara_sus_cuatro_imagenes() {
    let datos = ico();
    assert_eq!(&datos[0..6], &[0, 0, 1, 0, 4, 0]);
    assert_eq!(datos[6 + 16 * 3], 0, "el lado 256 se escribe como 0");
}
