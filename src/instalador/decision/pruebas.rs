//! Pruebas de `decision`.

use super::*;

/// Un día en segundos.
const DIA: u64 = 86_400;
/// Instante de referencia: 2026-12-06 00:00:00 UTC.
const AHORA: u64 = 1_796_515_200;

#[test]
fn sin_instalar_siempre_se_comprueba() {
    assert!(toca_comprobar(false, Some(AHORA), AHORA, DIA, false));
}

#[test]
fn dentro_del_intervalo_no_se_comprueba() {
    assert!(!toca_comprobar(
        true,
        Some(AHORA - DIA + 1),
        AHORA,
        DIA,
        false
    ));
}

#[test]
fn cumplido_el_intervalo_se_comprueba() {
    assert!(toca_comprobar(true, Some(AHORA - DIA), AHORA, DIA, false));
    assert!(toca_comprobar(true, None, AHORA, DIA, false));
}

#[test]
fn forzar_ignora_el_intervalo() {
    assert!(toca_comprobar(true, Some(AHORA), AHORA, 30 * DIA, true));
}

#[test]
fn reloj_hacia_atras_obliga_a_comprobar() {
    assert!(toca_comprobar(true, Some(AHORA + DIA), AHORA, DIA, false));
}

#[test]
fn solo_se_actualiza_a_una_version_posterior() {
    assert!(hay_que_actualizar(None, "2026.12.06"));
    assert!(hay_que_actualizar(Some("2026.11.30"), "2026.12.06"));
    assert!(!hay_que_actualizar(Some("2026.12.06"), "2026.12.06"));
    assert!(!hay_que_actualizar(Some("2026.12.06"), "2026.11.30"));
    assert!(hay_que_actualizar(Some("2026.12.06"), "2026.12.06.1"));
}

#[test]
fn las_cifras_se_comparan_como_numeros() {
    assert_eq!(comparar_versiones("v2.9.10", "v2.9.8"), Ordering::Greater);
    assert_eq!(
        comparar_versiones("autobuild-2026-12-05-12-43", "autobuild-2026-12-04-12-45"),
        Ordering::Greater
    );
    assert_eq!(comparar_versiones("v2.9.8", "v2.9.8"), Ordering::Equal);
}
