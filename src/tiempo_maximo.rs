//! Trabajos con tiempo máximo: si no acaban a tiempo, se les pide parar.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

/// Ejecuta `trabajo` y, si no ha acabado en `maximo`, llama a `detener`
/// desde otro hilo (para que el trabajo acabe, por ejemplo matando su
/// proceso). Espera siempre a que `trabajo` acabe.
///
/// # Devuelve
/// Lo que devuelve `trabajo` y si venció el tiempo (se llamó a `detener`).
pub fn con_tiempo_maximo<T>(
    maximo: Duration,
    detener: impl FnOnce() + Send,
    trabajo: impl FnOnce() -> T,
) -> (T, bool) {
    let (acabado, espera) = mpsc::channel::<()>();
    thread::scope(|hilos| {
        let vigilante = hilos.spawn(move || match espera.recv_timeout(maximo) {
            Err(RecvTimeoutError::Timeout) => {
                detener();
                true
            }
            Ok(()) | Err(RecvTimeoutError::Disconnected) => false,
        });
        let resultado = trabajo();
        // Si el vigilante ya venció, nadie recibe el aviso: da igual.
        let _ = acabado.send(());
        let vencido = vigilante
            .join()
            .unwrap_or_else(|panico| std::panic::resume_unwind(panico));
        (resultado, vencido)
    })
}

#[cfg(test)]
#[path = "tiempo_maximo/pruebas.rs"]
mod pruebas;
