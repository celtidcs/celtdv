//! Fecha civil UTC a partir de segundos Unix y las constantes de tiempo.
//!
//! Lógica pura. La conversión de días a fecha civil es el algoritmo
//! `civil_from_days` de Howard Hinnant
//! (<https://howardhinnant.github.io/date_algorithms.html#civil_from_days>).

/// Segundos que tiene un día.
pub const SEGUNDOS_POR_DIA: u64 = 86_400;
/// Segundos que tiene una hora.
pub const SEGUNDOS_POR_HORA: u64 = 3_600;
/// Segundos que tiene un minuto.
pub const SEGUNDOS_POR_MINUTO: u64 = 60;

/// Días del 0000-03-01 al 1970-01-01, el desplazamiento del algoritmo.
const DIAS_HASTA_1970: u64 = 719_468;
/// Días de una era de 400 años del calendario gregoriano.
const DIAS_POR_ERA: u64 = 146_097;
/// Años de una era.
const ANIOS_POR_ERA: u64 = 400;

/// Fecha y hora UTC, hasta el minuto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FechaUtc {
    pub anio: u64,
    pub mes: u64,
    pub dia: u64,
    pub hora: u64,
    pub minuto: u64,
}

/// Fecha civil UTC de unos segundos Unix.
#[must_use]
pub fn fecha_civil(segundos_unix: u64) -> FechaUtc {
    let resto = segundos_unix % SEGUNDOS_POR_DIA;
    let (anio, mes, dia) = civil_desde_dias(segundos_unix / SEGUNDOS_POR_DIA);
    FechaUtc {
        anio,
        mes,
        dia,
        hora: resto / SEGUNDOS_POR_HORA,
        minuto: (resto % SEGUNDOS_POR_HORA) / SEGUNDOS_POR_MINUTO,
    }
}

/// Año, mes y día de un número de días desde 1970-01-01. Las cifras
/// sueltas son las del algoritmo de Hinnant (días por año y por ciclo de
/// 4, 100 y 400 años, y la tabla de meses que empieza en marzo).
fn civil_desde_dias(dias: u64) -> (u64, u64, u64) {
    let z = dias + DIAS_HASTA_1970;
    let era = z / DIAS_POR_ERA;
    let doe = z - era * DIAS_POR_ERA;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let anio = yoe + era * ANIOS_POR_ERA + u64::from(mes <= 2);
    (anio, mes, dia)
}

#[cfg(test)]
mod pruebas;
