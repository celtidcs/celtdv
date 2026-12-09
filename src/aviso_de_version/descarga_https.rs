//! Descargador HTTPS de los componentes, con el cliente `ureq` que
//! reexporta aviso-version-github (un solo cliente HTTP en el programa).

use std::io::{Read, Write};
use std::time::Duration;

use aviso_version_github::{
    cabecera_de_usuario_para, proxy_del_sistema, ureq, ProgramaQueConsulta,
};

use super::NOMBRE_DEL_PROGRAMA;
use crate::config::{General, UrlHttps};
use crate::errores::{Error, Resultado};
use crate::instalador::descarga::{AvisoProgreso, FuenteDePaquetes};

/// Tamaño del búfer de lectura de la red: 64 KiB; equilibra llamadas al
/// sistema y memoria.
const TAMANO_BUFER_DESCARGA: usize = 64 * 1024;

/// Descargador HTTPS real: solo HTTPS, proxy del sistema, tiempos de espera
/// y tamaño máximo de la configuración.
pub struct DescargadorHttps {
    agente: ureq::Agent,
    agente_sin_redirecciones: ureq::Agent,
    limite_bytes: u64,
}

/// Redirecciones que sigue el agente que solo lee una redirección: ninguna.
/// Con cero, ureq devuelve la respuesta 3xx tal cual
/// (https://docs.rs/ureq/3.5.2/ureq/config/struct.ConfigBuilder.html#method.max_redirects).
const SIN_REDIRECCIONES: u32 = 0;

impl DescargadorHttps {
    /// Crea el descargador con los tiempos y el límite de la configuración.
    /// Se presenta con la misma cabecera User-Agent que el aviso de versión.
    pub fn nuevo(general: &General) -> Self {
        let cabecera =
            match ProgramaQueConsulta::nuevo(NOMBRE_DEL_PROGRAMA, env!("CARGO_PKG_VERSION")) {
                Ok(programa) => cabecera_de_usuario_para(Some(&programa)),
                // No ocurre con el nombre constante, que una prueba vigila.
                Err(_) => cabecera_de_usuario_para(None),
            };
        let configuracion = || {
            ureq::Agent::config_builder()
                .proxy(proxy_del_sistema())
                .https_only(true)
                .timeout_connect(Some(Duration::from_secs(
                    general.segundos_espera_conexion.get(),
                )))
                .timeout_global(Some(Duration::from_secs(
                    general.segundos_espera_total_paquete.get(),
                )))
                .user_agent(cabecera.clone())
        };
        Self {
            agente: configuracion().build().into(),
            agente_sin_redirecciones: configuracion()
                .max_redirects(SIN_REDIRECCIONES)
                .build()
                .into(),
            limite_bytes: general.bytes_maximos_por_paquete(),
        }
    }

    fn demasiado_grande(&self, url: &UrlHttps) -> Error {
        Error::PaqueteDemasiadoGrande {
            url: url.como_texto().to_string(),
            limite_bytes: self.limite_bytes,
        }
    }
}

impl FuenteDePaquetes for DescargadorHttps {
    fn descargar(
        &self,
        url: &UrlHttps,
        destino: &mut dyn Write,
        progreso: AvisoProgreso<'_>,
    ) -> Resultado<u64> {
        let texto_url = url.como_texto();
        let mut respuesta = self
            .agente
            .get(texto_url)
            .call()
            .map_err(|e| error_de_peticion(texto_url, e))?;
        let total = respuesta.body().content_length();
        if total.is_some_and(|t| t > self.limite_bytes) {
            return Err(self.demasiado_grande(url));
        }
        // El límite del lector es uno más que el propio, para que sea el
        // recuento de abajo el que detecte el exceso con el error tipado.
        let mut lector = respuesta
            .body_mut()
            .with_config()
            .limit(self.limite_bytes.saturating_add(1))
            .reader();
        let mut bufer = vec![0u8; TAMANO_BUFER_DESCARGA];
        let mut recibidos: u64 = 0;
        loop {
            let leidos = lector
                .read(&mut bufer)
                .map_err(|e| error_red(texto_url, &e))?;
            if leidos == 0 {
                break;
            }
            recibidos = recibidos.saturating_add(leidos as u64);
            if recibidos > self.limite_bytes {
                return Err(self.demasiado_grande(url));
            }
            destino
                .write_all(&bufer[..leidos])
                .map_err(|origen| Error::EscribirDescarga {
                    url: texto_url.to_string(),
                    origen,
                })?;
            progreso(recibidos, total);
        }
        Ok(recibidos)
    }

    fn redireccion(&self, url: &UrlHttps) -> Resultado<Option<String>> {
        self.redireccion_real(url)
    }
}

impl DescargadorHttps {
    fn redireccion_real(&self, url: &UrlHttps) -> Resultado<Option<String>> {
        let texto_url = url.como_texto();
        let respuesta = self
            .agente_sin_redirecciones
            .get(texto_url)
            .call()
            .map_err(|e| error_de_peticion(texto_url, e))?;
        if !respuesta.status().is_redirection() {
            return Ok(None);
        }
        Ok(respuesta
            .headers()
            .get(ureq::http::header::LOCATION)
            .and_then(|destino| destino.to_str().ok())
            .map(str::to_string))
    }
}

/// Traduce un error de ureq: estado HTTP de error o fallo de red.
fn error_de_peticion(url: &str, error: ureq::Error) -> Error {
    match error {
        ureq::Error::StatusCode(estado) => Error::RespuestaHttp {
            url: url.to_string(),
            estado,
        },
        otro => error_red(url, &otro),
    }
}

/// Error de red con la dirección y la descripción de la causa.
fn error_red(url: &str, causa: &dyn std::fmt::Display) -> Error {
    Error::Red {
        url: url.to_string(),
        detalle: causa.to_string(),
    }
}
