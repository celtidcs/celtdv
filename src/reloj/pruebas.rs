//! Pruebas de `reloj`.

use super::*;

#[test]
fn el_reloj_fijo_da_siempre_lo_mismo_y_el_del_sistema_avanza_desde_2026() {
    let fijo = RelojFijo(1_796_515_200);
    assert_eq!(fijo.segundos_unix(), 1_796_515_200);
    assert_eq!(fijo.segundos_unix(), 1_796_515_200);
    // 2026-12-01 00:00 UTC: el reloj del sistema no puede ir por detrás.
    assert!(RelojDelSistema.segundos_unix() >= 1_796_083_200);
}
