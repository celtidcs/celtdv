//! Pruebas de `calendario`.

use super::*;

#[test]
fn convierte_fechas_conocidas() {
    assert_eq!(
        fecha_civil(0),
        FechaUtc {
            anio: 1970,
            mes: 1,
            dia: 1,
            hora: 0,
            minuto: 0
        }
    );
    assert_eq!(
        fecha_civil(951_782_400),
        FechaUtc {
            anio: 2000,
            mes: 2,
            dia: 29,
            hora: 0,
            minuto: 0
        }
    );
    assert_eq!(
        fecha_civil(1_796_515_200 + 37_800),
        FechaUtc {
            anio: 2026,
            mes: 12,
            dia: 6,
            hora: 10,
            minuto: 30
        }
    );
    assert_eq!(
        fecha_civil(4_102_444_800 - 60),
        FechaUtc {
            anio: 2099,
            mes: 12,
            dia: 31,
            hora: 23,
            minuto: 59
        }
    );
}
