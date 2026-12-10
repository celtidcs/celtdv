//! Único módulo del programa que habla con la biblioteca aviso-version-github.
//!
//! Copiado del módulo `aviso_de_version` del ejemplo de referencia de la
//! biblioteca, con sus dos constantes puestas para CeltDV. El descargador
//! de los componentes, que usa el mismo cliente HTTP de la biblioteca, está
//! en [`crate::red`].

use aviso_version_github::{
    comprobar, proxy_del_sistema, ureq, AjustesDeVersionNueva, AvisoDeVersionNueva,
    ConsultaDeVersion, ConsultaHttps, FalloDeComprobacion, OrigenDeLasVersiones,
    ProgramaQueConsulta,
};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::{mpsc, Arc};
use std::thread;

/// Nombre con que el programa se presenta en la cabecera User-Agent. Cada programa pone el
/// suyo: letras, cifras, puntos, guiones y guiones bajos, empezando por letra o cifra.
pub const NOMBRE_DEL_PROGRAMA: &str = crate::identidad::NOMBRE_TECNICO;

/// Repositorio dueño/nombre donde el programa publica sus versiones. Es el valor de fábrica
/// de las preferencias; el usuario puede cambiarlo.
pub const REPOSITORIO_DE_VERSIONES_POR_DEFECTO: &str = crate::identidad::REPOSITORIO;

/// Nombre del hilo de trabajo, para reconocerlo en un depurador o en un volcado.
const NOMBRE_DEL_HILO: &str = "aviso-de-version";

/// Estado con que GitHub responde a la última publicación de un repositorio
/// que no tiene ninguna estable, y también al que no existe o no es público
/// (https://docs.github.com/en/rest/releases/releases#get-the-latest-release).
const ESTADO_SIN_PUBLICACION_ESTABLE: u16 = 404;

/// Final de la dirección de la última publicación que construye la
/// biblioteca (`…/releases/latest`).
const FINAL_DE_LA_ULTIMA: &str = "/latest";

/// Lo que sustituye a [`FINAL_DE_LA_ULTIMA`] para pedir la lista con una sola
/// publicación, la más reciente (`…/releases?per_page=1`,
/// https://docs.github.com/en/rest/releases/releases#list-releases). Con un
/// repositorio que no existe la lista también da 404; con uno sin
/// publicaciones, una lista vacía.
const FINAL_DE_LA_LISTA: &str = "?per_page=1";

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
    match ProgramaQueConsulta::nuevo(NOMBRE_DEL_PROGRAMA, crate::VERSION) {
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
            let resultado = comprobar(version_local, &origen, consulta.as_ref());
            let aviso = decidir(resultado, &origen, consulta.as_ref(), &registrar_en_el_hilo);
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
/// fallo si lo hay. Que el repositorio no tenga todavía ninguna publicación estable no es
/// un fallo: no hay nada más nuevo que avisar.
fn decidir(
    resultado: Result<Option<AvisoDeVersionNueva>, FalloDeComprobacion>,
    origen: &OrigenDeLasVersiones,
    consulta: &dyn ConsultaDeVersion,
    registrar: &Registro,
) -> ResultadoDeVersion {
    resultado.unwrap_or_else(|fallo| {
        if !es_sin_publicacion_estable(&fallo) {
            registrar(&fallo);
            return None;
        }
        match lista_de_publicaciones(origen, consulta) {
            ListaDePublicaciones::SinEstables => {}
            ListaDePublicaciones::NoExiste => registrar(&RepositorioNoDisponible {
                url: origen.url_de_consulta(),
            }),
            ListaDePublicaciones::ConEstablesOIlegible => registrar(&fallo),
        }
        None
    })
}

/// El repositorio de versiones no responde: la última publicación y la
/// lista dan 404. El texto se compone en [`crate::textos`].
struct RepositorioNoDisponible {
    url: String,
}

impl fmt::Display for RepositorioNoDisponible {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&crate::textos::repositorio_de_versiones_no_disponible(
            &self.url,
        ))
    }
}

/// Lo que dice la lista de publicaciones cuando la última da 404.
#[derive(Debug, PartialEq, Eq)]
enum ListaDePublicaciones {
    /// La lista existe y no tiene ninguna publicación estable.
    SinEstables,
    /// La lista también da 404: el repositorio no existe o no es público.
    NoExiste,
    /// Tiene alguna estable, no se entiende o falla por otra causa.
    ConEstablesOIlegible,
}

/// Si el fallo es el estado con que GitHub responde cuando no hay publicación estable.
/// La biblioteca lo entrega con el texto del error de ureq.
fn es_sin_publicacion_estable(fallo: &FalloDeComprobacion) -> bool {
    let esperado = ureq::Error::StatusCode(ESTADO_SIN_PUBLICACION_ESTABLE).to_string();
    matches!(fallo, FalloDeComprobacion::Red(texto) if *texto == esperado)
}

/// Pide la publicación más reciente de la lista y dice qué hay. Si la lista no se puede
/// pedir por otra causa o no se entiende, no se puede afirmar nada y el fallo original se
/// registra.
fn lista_de_publicaciones(
    origen: &OrigenDeLasVersiones,
    consulta: &dyn ConsultaDeVersion,
) -> ListaDePublicaciones {
    let ultima = origen.url_de_consulta();
    let Some(base) = ultima.strip_suffix(FINAL_DE_LA_ULTIMA) else {
        return ListaDePublicaciones::ConEstablesOIlegible;
    };
    match consulta.pedir(&format!("{base}{FINAL_DE_LA_LISTA}")) {
        Ok(texto) if lista_sin_estables(&texto) => ListaDePublicaciones::SinEstables,
        Err(fallo) if es_sin_publicacion_estable(&fallo) => ListaDePublicaciones::NoExiste,
        _ => ListaDePublicaciones::ConEstablesOIlegible,
    }
}

/// Campos que se leen de cada publicación de la lista.
#[derive(Deserialize)]
struct PublicacionDeLaLista {
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Si el texto es una lista JSON de publicaciones sin ninguna estable (ni borrador ni
/// previa).
fn lista_sin_estables(texto: &str) -> bool {
    serde_json::from_str::<Vec<PublicacionDeLaLista>>(texto)
        .is_ok_and(|lista| lista.iter().all(|p| p.draft || p.prerelease))
}

#[cfg(test)]
mod pruebas;
