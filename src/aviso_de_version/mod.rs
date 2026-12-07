//! Único módulo del programa que habla con la biblioteca aviso-version-github.
//!
//! Copiado del módulo `aviso_de_version` del ejemplo de referencia de la
//! biblioteca, con sus dos constantes puestas para CeltDV. Además contiene,
//! en [`descarga_https`], el descargador HTTPS de los componentes, que usa el
//! cliente `ureq` reexportado por la biblioteca para no llevar dos clientes
//! HTTP en el programa.

pub mod descarga_https;

use aviso_version_github::{
    comprobar, proxy_del_sistema, AjustesDeVersionNueva, AvisoDeVersionNueva, ConsultaDeVersion,
    ConsultaHttps, FalloDeComprobacion, OrigenDeLasVersiones, ProgramaQueConsulta,
};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::{mpsc, Arc};
use std::thread;

/// Nombre con que el programa se presenta en la cabecera User-Agent. Cada programa pone el
/// suyo: letras, cifras, puntos, guiones y guiones bajos, empezando por letra o cifra.
pub const NOMBRE_DEL_PROGRAMA: &str = "celtdv";

/// Repositorio dueño/nombre donde el programa publica sus versiones. Es el valor de fábrica
/// de las preferencias; el usuario puede cambiarlo.
pub const REPOSITORIO_DE_VERSIONES_POR_DEFECTO: &str = "celtidcs/celtdv";

/// Nombre del hilo de trabajo, para reconocerlo en un depurador o en un volcado.
const NOMBRE_DEL_HILO: &str = "aviso-de-version";

/// Lo que el programa guarda en sus preferencias sobre el aviso de versión nueva.
///
/// Los dos campos tienen estos nombres en todos los programas. Al leer unas preferencias
/// sin ellos, la comprobación queda activada y con los ajustes de fábrica.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreferenciasDeVersion {
    /// Si el usuario quiere que el programa compruebe al arrancar si hay versión nueva.
    #[serde(default = "activada_por_defecto")]
    pub comprobar_version_nueva: bool,
    /// De qué repositorio y servidor se pregunta, y con qué límites.
    #[serde(default = "ajustes_de_fabrica")]
    pub ajustes_de_version: AjustesDeVersionNueva,
}

impl Default for PreferenciasDeVersion {
    /// Comprobación activada con los ajustes de fábrica.
    fn default() -> Self {
        Self {
            comprobar_version_nueva: activada_por_defecto(),
            ajustes_de_version: ajustes_de_fabrica(),
        }
    }
}

/// La comprobación viene activada de fábrica.
fn activada_por_defecto() -> bool {
    true
}

/// Ajustes de fábrica: el repositorio del programa en github.com y los límites de la
/// biblioteca.
pub fn ajustes_de_fabrica() -> AjustesDeVersionNueva {
    AjustesDeVersionNueva::para_repositorio(REPOSITORIO_DE_VERSIONES_POR_DEFECTO)
}

/// Dónde deja el programa los fallos. El programa real pasa su sistema de registro; nunca
/// se muestran al usuario como un error.
pub type Registro = Arc<dyn Fn(&dyn fmt::Display) + Send + Sync>;

/// Lo que llega por el canal cuando termina la comprobación: el aviso, o nada si el programa
/// ya está al día o la comprobación falló (y el fallo ya se registró).
pub type ResultadoDeVersion = Option<AvisoDeVersionNueva>;

/// La consulta real: HTTPS, con el proxy del sistema y el programa identificado.
///
/// Es la que pasa el programa como fabricar. Las pruebas pasan una consulta falsa.
pub fn consulta_real(origen: &OrigenDeLasVersiones) -> Box<dyn ConsultaDeVersion> {
    match ProgramaQueConsulta::nuevo(NOMBRE_DEL_PROGRAMA, env!("CARGO_PKG_VERSION")) {
        Ok(programa) => Box::new(ConsultaHttps::para_programa(
            origen,
            proxy_del_sistema(),
            &programa,
        )),
        // No ocurre con un nombre constante válido, que una prueba vigila; si ocurriera, la
        // consulta sale solo con el nombre de la biblioteca.
        Err(_) => Box::new(ConsultaHttps::nueva(origen, proxy_del_sistema())),
    }
}

/// Arranca la comprobación en un hilo de trabajo y devuelve el canal por el que llegará el
/// resultado, o None si no hay nada que esperar.
///
/// Con la opción desactivada, o con unos ajustes que no superan la validación, no se llama a
/// fabricar: no llega a existir nada capaz de salir a la red. Un fallo de validación, de red
/// o de respuesta se registra y nunca provoca un pánico. El hilo de la interfaz no espera:
/// recoge el resultado con try_recv cuando le venga bien.
pub fn arrancar<F>(
    preferencias: &PreferenciasDeVersion,
    version_local: &'static str,
    fabricar: F,
    registrar: Registro,
) -> Option<mpsc::Receiver<ResultadoDeVersion>>
where
    F: FnOnce(&OrigenDeLasVersiones) -> Box<dyn ConsultaDeVersion>,
{
    if !preferencias.comprobar_version_nueva {
        return None;
    }
    let origen = match OrigenDeLasVersiones::desde_ajustes(&preferencias.ajustes_de_version) {
        Ok(origen) => origen,
        Err(fallo) => {
            registrar(&fallo);
            return None;
        }
    };
    let consulta = fabricar(&origen);
    let (enviar, recibir) = mpsc::channel();
    let registrar_en_el_hilo = Arc::clone(&registrar);
    let hilo = thread::Builder::new()
        .name(NOMBRE_DEL_HILO.to_string())
        .spawn(move || {
            let aviso = decidir(
                comprobar(version_local, &origen, consulta.as_ref()),
                &registrar_en_el_hilo,
            );
            // Si el programa ya cerró el receptor, nadie espera el resultado: no es un fallo.
            let _ = enviar.send(aviso);
        });
    match hilo {
        Ok(_) => Some(recibir),
        Err(error) => {
            registrar(&error);
            None
        }
    }
}

/// Convierte el resultado de la biblioteca en lo que espera la interfaz, registrando el
/// fallo si lo hay.
fn decidir(
    resultado: Result<Option<AvisoDeVersionNueva>, FalloDeComprobacion>,
    registrar: &Registro,
) -> ResultadoDeVersion {
    resultado.unwrap_or_else(|fallo| {
        registrar(&fallo);
        None
    })
}

#[cfg(test)]
mod pruebas;
