//! Pruebas de `tiempo_maximo`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use super::*;

/// Tiempo de las pruebas: corto, pero muy por encima de lo que tarda en
/// arrancar un hilo.
const MAXIMO: Duration = Duration::from_millis(200);

#[test]
fn un_trabajo_que_vence_se_detiene_y_se_dice() {
    let (detener, detenido) = mpsc::channel::<()>();
    let (resultado, vencido) = con_tiempo_maximo(
        MAXIMO,
        move || {
            let _ = detener.send(());
        },
        // El trabajo solo acaba cuando lo detienen.
        || detenido.recv_timeout(Duration::from_secs(30)).is_ok(),
    );
    assert!(resultado, "el trabajo se detuvo");
    assert!(vencido);
}

#[test]
fn un_trabajo_rapido_no_se_detiene() {
    let detenido = AtomicBool::new(false);
    let (resultado, vencido) = con_tiempo_maximo(
        Duration::from_secs(30),
        || detenido.store(true, Ordering::SeqCst),
        || 7,
    );
    assert_eq!(resultado, 7);
    assert!(!vencido);
    assert!(!detenido.load(Ordering::SeqCst));
}
