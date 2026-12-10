//! Cuándo se avisa del progreso de una descarga. Lógica pura.

/// Paso en puntos porcentuales entre dos avisos de progreso (el mismo que
/// mostraba la v0.2.0).
const PASO_PORCENTAJE: u64 = 10;

/// Bytes entre dos avisos cuando el servidor no anuncia el tamaño: 10 MB.
pub(super) const PASO_BYTES_SIN_TOTAL: u64 = 10_000_000;

/// Porcentaje completo.
const CIEN_POR_CIEN: u64 = 100;

/// Avance de una descarga.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Avance {
    /// Porcentaje completado.
    Porcentaje(u64),
    /// Bytes recibidos (el servidor no anunció el total).
    Bytes(u64),
}

/// Decide si hay que avisar del progreso y con qué valor.
///
/// Lógica pura. Se avisa cada [`PASO_PORCENTAJE`] puntos si se conoce el
/// total, o cada [`PASO_BYTES_SIN_TOTAL`] bytes si no. El 100 % se avisa
/// siempre una vez, aunque llegue en un salto menor que el paso (defecto de
/// la v0.2.0, que podía no mostrarlo).
pub fn avance_a_notificar(
    ultimo: Option<Avance>,
    recibidos: u64,
    total: Option<u64>,
) -> Option<Avance> {
    match total.filter(|t| *t > 0) {
        Some(t) => {
            let porcentaje = (recibidos.saturating_mul(CIEN_POR_CIEN) / t).min(CIEN_POR_CIEN);
            let anterior = match ultimo {
                Some(Avance::Porcentaje(p)) => p,
                _ => 0,
            };
            let paso_cumplido = porcentaje >= anterior + PASO_PORCENTAJE;
            let completo_nuevo = porcentaje == CIEN_POR_CIEN && anterior < CIEN_POR_CIEN;
            (paso_cumplido || completo_nuevo).then_some(Avance::Porcentaje(porcentaje))
        }
        None => {
            let anterior = match ultimo {
                Some(Avance::Bytes(b)) => b,
                _ => 0,
            };
            (recibidos >= anterior + PASO_BYTES_SIN_TOTAL).then_some(Avance::Bytes(recibidos))
        }
    }
}
