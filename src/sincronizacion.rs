//! Cerrojos tolerantes al envenenamiento.
//!
//! Un `Mutex` queda envenenado si un hilo entra en pánico mientras lo
//! tiene. En CeltDV todo lo que protegen los cerrojos (el permiso vacío
//! de los binarios, las listas, el historial, el último error y el PID
//! del proceso) se cambia en operaciones completas que no dejan el dato a
//! medias, así que tras un pánico el dato sigue siendo válido y se puede
//! seguir usando. Por eso aquí se toma el cerrojo aunque esté envenenado,
//! en vez de propagar el pánico a la interfaz.

use std::sync::{
    Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError,
};

/// Toma `mutex` esperando si está ocupado, aunque esté envenenado.
pub fn bloquear<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Intenta tomar `mutex` sin esperar: `None` si otro lo tiene. Un cerrojo
/// envenenado cuenta como libre.
pub fn intentar_bloquear<T>(mutex: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match mutex.try_lock() {
        Ok(permiso) => Some(permiso),
        Err(TryLockError::Poisoned(envenenado)) => Some(envenenado.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Toma `cerrojo` para leer, esperando si alguien lo tiene para escribir,
/// aunque esté envenenado. Varios lectores lo tienen a la vez.
pub fn leer<T>(cerrojo: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    cerrojo.read().unwrap_or_else(PoisonError::into_inner)
}

/// Intenta tomar `cerrojo` para escribir sin esperar: `None` si alguien lo
/// tiene. Un cerrojo envenenado cuenta como libre.
pub fn intentar_escribir<T>(cerrojo: &RwLock<T>) -> Option<RwLockWriteGuard<'_, T>> {
    match cerrojo.try_write() {
        Ok(permiso) => Some(permiso),
        Err(TryLockError::Poisoned(envenenado)) => Some(envenenado.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

#[cfg(test)]
mod pruebas;
