//! Pruebas de `sincronizacion`.

use std::sync::{Arc, Mutex};

use super::*;

fn envenenado() -> Arc<Mutex<u32>> {
    let mutex = Arc::new(Mutex::new(7));
    let copia = Arc::clone(&mutex);
    let _ = std::thread::spawn(move || {
        let _permiso = copia.lock();
        panic!("pánico a propósito con el cerrojo tomado");
    })
    .join();
    assert!(mutex.is_poisoned());
    mutex
}

#[test]
fn un_cerrojo_envenenado_se_sigue_pudiendo_tomar() {
    let mutex = envenenado();
    assert_eq!(*bloquear(&mutex), 7);
    assert_eq!(intentar_bloquear(&mutex).map(|v| *v), Some(7));
}

#[test]
fn intentar_bloquear_no_espera_si_esta_ocupado() {
    let mutex = Mutex::new(1);
    let permiso = bloquear(&mutex);
    assert!(intentar_bloquear(&mutex).is_none());
    drop(permiso);
    assert!(intentar_bloquear(&mutex).is_some());
}
