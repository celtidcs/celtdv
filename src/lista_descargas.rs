//! Recorrido de una lista de descargas: en qué orden se descargan, cuándo
//! se para y cómo termina.
//!
//! Lógica de dominio, sin interfaz ni procesos: la entrada y la salida
//! (lanzar yt-dlp, anotar el historial, avisar a la interfaz) pasan por
//! [`PuertoLista`].
//!
//! Reglas:
//! - Antes de cada vídeo se mira si el usuario pidió detener.
//! - Cada vídeo descargado, cancelado o fallido se anota.
//! - Un vídeo cancelado corta la lista entera: no se descarga ninguno más.
//! - Un vídeo fallido no corta la lista; el final lo resume
//!   [`fin_de_lista`].
//!
//! La interfaz usa [`recorrer_con_control`]: el mismo control descarga cada
//! vídeo y dice si se pidió detener, así que su puerto
//! ([`PuertoDescarga`]) no decide nada sobre la cancelación.

use std::path::PathBuf;

use crate::errores::{Error, Resultado};
use crate::estado_descarga::{fin_de_lista, Cancelable, FinDescarga};
use crate::historial::ResultadoDescarga;
use crate::textos;

/// Entrada y salida del recorrido de la lista.
pub trait PuertoLista<T> {
    /// Indica si el usuario pidió detener.
    fn cancelado(&self) -> bool;
    /// Empieza el vídeo `posicion` (desde 1) de `total`.
    fn empezar(&mut self, posicion: usize, total: usize, trabajo: &T);
    /// Descarga un vídeo y devuelve sus archivos finales.
    ///
    /// # Errores
    /// [`Error::Cancelada`] si se detuvo; cualquier otro si falló.
    fn descargar(&mut self, trabajo: &T) -> Resultado<Vec<PathBuf>>;
    /// Anota cómo terminó un vídeo.
    fn anotar(&mut self, trabajo: &T, archivos: Vec<PathBuf>, resultado: ResultadoDescarga);
}

/// Descarga `trabajos` en orden con `puerto` y devuelve cómo terminó.
pub fn recorrer<T>(trabajos: &[T], puerto: &mut dyn PuertoLista<T>) -> FinDescarga {
    let total = trabajos.len();
    let mut fallidos = 0;
    let mut ultimo_error = None;
    for (indice, trabajo) in trabajos.iter().enumerate() {
        if puerto.cancelado() {
            return FinDescarga::Cancelada;
        }
        puerto.empezar(indice + 1, total, trabajo);
        match puerto.descargar(trabajo) {
            Ok(archivos) => puerto.anotar(trabajo, archivos, ResultadoDescarga::Completada),
            Err(Error::Cancelada) => {
                puerto.anotar(trabajo, Vec::new(), ResultadoDescarga::Cancelada);
                return FinDescarga::Cancelada;
            }
            Err(error) => {
                puerto.anotar(
                    trabajo,
                    Vec::new(),
                    ResultadoDescarga::Fallida(error.to_string()),
                );
                fallidos += 1;
                ultimo_error = Some(textos::estado_error(&error));
            }
        }
    }
    fin_de_lista(total, fallidos, ultimo_error, textos::lista_con_fallos)
}

/// Entrada y salida de una lista que se descarga con un control `C`: como
/// [`PuertoLista`], pero sin decidir si se pidió detener; eso lo dice el
/// control, que [`recorrer_con_control`] entrega a cada descarga.
pub trait PuertoDescarga<T, C: ?Sized> {
    /// Empieza el vídeo `posicion` (desde 1) de `total`.
    fn empezar(&mut self, posicion: usize, total: usize, trabajo: &T);
    /// Descarga un vídeo con `control` y devuelve sus archivos finales.
    ///
    /// # Errores
    /// [`Error::Cancelada`] si se detuvo; cualquier otro si falló.
    fn descargar(&mut self, trabajo: &T, control: &C) -> Resultado<Vec<PathBuf>>;
    /// Anota cómo terminó un vídeo.
    fn anotar(&mut self, trabajo: &T, archivos: Vec<PathBuf>, resultado: ResultadoDescarga);
}

/// Descarga `trabajos` en orden con `puerto`, con las reglas de
/// [`recorrer`]: antes de cada vídeo mira si se pidió detener en
/// `control`, y descarga cada vídeo con ese mismo `control`.
pub fn recorrer_con_control<T, C: Cancelable + ?Sized>(
    trabajos: &[T],
    control: &C,
    puerto: &mut dyn PuertoDescarga<T, C>,
) -> FinDescarga {
    recorrer(trabajos, &mut ConControl { control, puerto })
}

/// Une un [`PuertoDescarga`] con su control para recorrerlo como un
/// [`PuertoLista`].
struct ConControl<'a, T, C: ?Sized> {
    control: &'a C,
    puerto: &'a mut dyn PuertoDescarga<T, C>,
}

impl<T, C: Cancelable + ?Sized> PuertoLista<T> for ConControl<'_, T, C> {
    fn cancelado(&self) -> bool {
        self.control.fue_cancelado()
    }

    fn empezar(&mut self, posicion: usize, total: usize, trabajo: &T) {
        self.puerto.empezar(posicion, total, trabajo);
    }

    fn descargar(&mut self, trabajo: &T) -> Resultado<Vec<PathBuf>> {
        self.puerto.descargar(trabajo, self.control)
    }

    fn anotar(&mut self, trabajo: &T, archivos: Vec<PathBuf>, resultado: ResultadoDescarga) {
        self.puerto.anotar(trabajo, archivos, resultado);
    }
}

#[cfg(test)]
mod pruebas;
