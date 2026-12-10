//! El puerto de la lista de descargas en la interfaz: yt-dlp a través del
//! servicio, el historial y los avisos a la ventana.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use crate::argumentos::{Formato, PeticionDescarga, UrlVideo};
use crate::carpeta_destino::CarpetaDestino;
use crate::descargado::Descargado;
use crate::errores::Resultado;
use crate::estado_descarga::FinDescarga;
use crate::historial::{EntradaHistorial, FormatoAnotado, ResultadoDescarga};
use crate::lista_descargas::{self, PuertoDescarga};
use crate::proceso::{ControlProceso, LineaSalida, ReceptorLineas};
use crate::rutas;
use crate::servicio::{Servicio, ServicioDeLaInterfaz};
use crate::textos;

use super::Mensaje;

/// Un vídeo que descargar: su URL, el título para el historial y el formato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trabajo {
    pub url: UrlVideo,
    pub titulo: String,
    pub formato: Formato,
}

/// Lo que el hilo de trabajo necesita para descargar. `control` es el que
/// guarda la descarga en curso, para que Detener llegue al proceso.
pub(super) struct DescargaPreparada {
    pub(super) contexto: Servicio,
    pub(super) carpeta: CarpetaDestino,
    pub(super) trabajos: Vec<Trabajo>,
    pub(super) control: Arc<ControlProceso>,
}

/// Descarga los trabajos en orden con `control` (ver
/// [`lista_descargas::recorrer_con_control`]) y devuelve el estado final.
pub(super) fn descargar_en_orden(
    contexto: &(dyn ServicioDeLaInterfaz + Send + Sync),
    trabajos: &[Trabajo],
    carpeta: &CarpetaDestino,
    control: &ControlProceso,
    emisor: &Sender<Mensaje>,
) -> FinDescarga {
    let mut puerto = PuertoInterfaz {
        contexto,
        carpeta,
        emisor,
    };
    lista_descargas::recorrer_con_control(trabajos, control, &mut puerto)
}

/// Entrada y salida de la lista: yt-dlp a través del servicio, el
/// historial y los avisos a la interfaz.
pub(super) struct PuertoInterfaz<'a> {
    pub(super) contexto: &'a (dyn ServicioDeLaInterfaz + Send + Sync),
    pub(super) carpeta: &'a CarpetaDestino,
    pub(super) emisor: &'a Sender<Mensaje>,
}

impl PuertoDescarga<Trabajo, ControlProceso> for PuertoInterfaz<'_> {
    fn empezar(&mut self, posicion: usize, total: usize, trabajo: &Trabajo) {
        let _ = self
            .emisor
            .send(Mensaje::ProgresoLista { actual: posicion });
        if total > 1 {
            let _ = self.emisor.send(Mensaje::Linea(textos::progreso_lista(
                posicion,
                total,
                &trabajo.titulo,
            )));
        }
    }

    fn descargar(&mut self, trabajo: &Trabajo, control: &ControlProceso) -> Resultado<Descargado> {
        let peticion = PeticionDescarga {
            url: trabajo.url.clone(),
            carpeta_destino: self.carpeta.clone(),
            formato: trabajo.formato,
        };
        let emisor_lineas = self.emisor.clone();
        let receptor: ReceptorLineas = Arc::new(move |linea: LineaSalida| {
            let _ = emisor_lineas.send(Mensaje::Linea(textos::describir_linea(&linea)));
        });
        self.contexto.descargar(&peticion, receptor, control)
    }

    fn anotar(&mut self, trabajo: &Trabajo, archivos: Vec<PathBuf>, resultado: ResultadoDescarga) {
        let entrada = EntradaHistorial {
            fecha: self.contexto.ahora(),
            titulo: trabajo.titulo.clone(),
            url: trabajo.url.como_texto().to_string(),
            formato: FormatoAnotado::Pedido(trabajo.formato),
            carpeta: rutas::sin_prefijo_extendido(self.carpeta.ruta()),
            archivos: archivos
                .iter()
                .map(|archivo| rutas::sin_prefijo_extendido(archivo))
                .collect(),
            resultado,
        };
        // Si el historial no se puede guardar, el servicio ya lo anotó en el
        // registro; la descarga sigue siendo válida.
        let _ = self.contexto.anotar_historial(entrada);
        let _ = self.emisor.send(Mensaje::HistorialCambiado);
    }
}
