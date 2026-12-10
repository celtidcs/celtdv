//! Descarga de paquetes por HTTPS.
//!
//! [`FuenteDePaquetes`] es la abstracción que usa el instalador; en
//! producción se usa el descargador HTTPS de
//! [`crate::red::descarga_https`] y en las pruebas una fuente
//! simulada sin red.

use std::io::Write;

use crate::config::UrlHttps;
use crate::errores::Resultado;

/// Avance de una descarga: bytes recibidos y total anunciado si se conoce.
pub type AvisoProgreso<'a> = &'a mut dyn FnMut(u64, Option<u64>);

/// Origen de los paquetes. Escribe el contenido de una dirección en un
/// destino e informa del avance.
pub trait FuenteDePaquetes {
    /// Descarga `url` en `destino`.
    ///
    /// # Devuelve
    /// Los bytes escritos.
    ///
    /// # Errores
    /// [`crate::errores::Error::Red`], `RespuestaHttp`,
    /// `PaqueteDemasiadoGrande` o `EscribirDescarga`.
    fn descargar(
        &self,
        url: &UrlHttps,
        destino: &mut dyn Write,
        progreso: AvisoProgreso<'_>,
    ) -> Resultado<u64>;

    /// Pide `url` sin seguir redirecciones.
    ///
    /// # Devuelve
    /// El destino de la redirección (cabecera `Location`), o `None` si la
    /// respuesta no es una redirección.
    ///
    /// # Errores
    /// [`crate::errores::Error::Red`] o `RespuestaHttp`.
    /// Descarga una respuesta pequeña (una lista de huellas o su firma).
    /// Por defecto es [`FuenteDePaquetes::descargar`] sin progreso; el
    /// descargador real le da un tiempo máximo más corto.
    ///
    /// # Errores
    /// Los de [`FuenteDePaquetes::descargar`].
    fn descargar_pequeno(&self, url: &UrlHttps, destino: &mut dyn Write) -> Resultado<u64> {
        self.descargar(url, destino, &mut |_, _| {})
    }

    fn redireccion(&self, url: &UrlHttps) -> Resultado<Option<String>>;
}
