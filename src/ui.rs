//! Interfaz gráfica con egui (eframe).
//!
//! Solo presenta y recoge datos: toda operación pasa por
//! [`crate::servicio::Contexto`] y se ejecuta en hilos de trabajo para no
//! bloquear el hilo de la interfaz. Los textos salen de [`crate::textos`].
//!
//! [`Aplicacion::dibujar`] es la única función de dibujo: la llama la
//! ventana de eframe y, sin ventana, la inspección ([`crate::inspeccion`]).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use eframe::egui;

use crate::argumentos::Resolucion;
use crate::aviso_de_version::{self, ResultadoDeVersion};
use crate::carpeta_destino::CarpetaDestino;
use crate::descarga_en_curso::DescargaEnCurso;
use crate::errores::{Error, Resultado};
pub use crate::estado_descarga::EstadoDescarga;
use crate::estado_descarga::FinDescarga;
use crate::formatos::InfoConsulta;
use crate::historial::EntradaHistorial;
use crate::icono;
use crate::instalador::{EventoPreparacion, ModoDeComprobacion, ResultadoComprobacion};
use crate::plataforma::Componente;
use crate::proceso::ControlProceso;
use crate::servicio::{Contexto, Servicio, ServicioDeLaInterfaz, VersionInstalada};
use crate::textos;

use componentes::PanelComponentes;
pub use formulario::{EleccionFormato, EntradaMarcable, EstadoConsulta, Formulario};
#[cfg(test)]
use puerto::Trabajo;
use puerto::{descargar_en_orden, DescargaPreparada};
pub use registro_visible::Registro;
#[cfg(test)]
use registro_visible::LINEAS_MAXIMAS_REGISTRO;

/// Identificador de la aplicación para el escritorio: el app_id de
/// Wayland (`xdg_toplevel.set_app_id`) y la clase de la ventana en X11. El
/// escritorio busca el icono en el archivo `<identificador>.desktop`, que
/// lleva el paquete de Linux
/// (https://specifications.freedesktop.org/desktop-entry-spec/latest/).
pub const ID_DE_LA_APLICACION: &str = crate::identidad::NOMBRE_VISIBLE;

/// Tamaño inicial del área de la ventana en puntos lógicos. Cabe entero,
/// centrado, en [`PANTALLA_MINIMA`] con la barra de tareas
/// ([`cabe_centrada`]); lo que no cabe se alcanza con el desplazamiento de
/// la pantalla principal.
pub const TAMANO_VENTANA: [f32; 2] = [720.0, 580.0];

/// Tamaño mínimo del área de la ventana: el ancho en que aún caben los
/// campos con su botón al lado y la fila de botones.
pub const TAMANO_MINIMO_VENTANA: [f32; 2] = [560.0, 400.0];

// El mínimo no puede pasar del tamaño inicial.
const _: () = assert!(
    TAMANO_MINIMO_VENTANA[0] <= TAMANO_VENTANA[0] && TAMANO_MINIMO_VENTANA[1] <= TAMANO_VENTANA[1]
);

/// Pantalla más pequeña en que la ventana inicial debe caber entera
/// (orden del autor del 2026-12-09: 1024×768 con barra de tareas).
pub const PANTALLA_MINIMA: [f32; 2] = [1024.0, 768.0];

/// Alto de la barra de tareas de Windows 11 a escala 100 %, medido en una
/// captura de 1024×768 (de la fila 720 a la 768).
pub const ALTO_BARRA_DE_TAREAS: f32 = 48.0;

/// Lo que el marco de la ventana añade al área, ancho y alto: bordes de 8
/// puntos por lado y barra de título de 32, con margen sobre lo medido en
/// la misma captura de Windows 11.
pub const MARCO_DE_LA_VENTANA: [f32; 2] = [16.0, 40.0];

/// Indica si una ventana con área `tamano`, centrada como la centra eframe
/// (`(pantalla - área) / 2`, función `initialize_or_update_viewport_builder`
/// de eframe 0.37, `src/native/epi_integration.rs`), queda entera en
/// `pantalla` sin tapar la barra de tareas. Lógica pura.
#[must_use]
pub fn cabe_centrada(
    tamano: [f32; 2],
    pantalla: [f32; 2],
    marco: [f32; 2],
    alto_barra_de_tareas: f32,
) -> bool {
    let [ancho, alto] = tamano;
    let izquierda = (pantalla[0] - ancho) / 2.0;
    let arriba = (pantalla[1] - alto) / 2.0;
    izquierda >= 0.0
        && arriba >= 0.0
        && izquierda + ancho + marco[0] <= pantalla[0]
        && arriba + alto + marco[1] <= pantalla[1] - alto_barra_de_tareas
}

/// Origen de las anotaciones del registro de errores.
const ORIGEN_AVISO_VERSION: &str = "aviso de versión";
const ORIGEN_INTERFAZ: &str = "interfaz";

/// Cómo arranca la aplicación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arranque {
    /// Comprueba e instala los componentes al arrancar.
    pub comprobar_al_arrancar: bool,
    /// Permite los diálogos nativos (elegir carpeta). Se desactivan en la
    /// inspección, donde nadie podría cerrarlos.
    pub dialogos_nativos: bool,
    /// Comprueba si hay versión nueva de CeltDV.
    pub aviso_de_version: bool,
}

impl Arranque {
    /// Arranque normal con ventana.
    pub const NORMAL: Arranque = Arranque {
        comprobar_al_arrancar: true,
        dialogos_nativos: true,
        aviso_de_version: true,
    };

    /// Arranque de la inspección sin ventana: sin trabajos de arranque ni
    /// diálogos nativos, que nadie podría cerrar.
    pub const INSPECCION: Arranque = Arranque {
        comprobar_al_arrancar: false,
        dialogos_nativos: false,
        aviso_de_version: false,
    };
}

/// Abre la ventana y ejecuta el bucle de eventos.
///
/// # Errores
/// El de eframe si no se puede crear la ventana.
pub fn ejecutar(contexto: Result<Contexto, Error>) -> Result<(), eframe::Error> {
    let icono_ventana = egui::IconData {
        rgba: icono::rgba(icono::LADO_VENTANA),
        width: icono::LADO_VENTANA,
        height: icono::LADO_VENTANA,
    };
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(TAMANO_VENTANA)
            .with_min_inner_size(TAMANO_MINIMO_VENTANA)
            .with_title(textos::TITULO)
            .with_app_id(ID_DE_LA_APLICACION)
            .with_icon(Arc::new(icono_ventana))
            .with_resizable(true),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        textos::TITULO,
        opciones,
        Box::new(|_cc| Ok(Box::new(Aplicacion::nueva(contexto, Arranque::NORMAL)))),
    )
}

/// Mensajes de los hilos de trabajo hacia la interfaz.
pub(crate) enum Mensaje {
    /// Línea para el registro visible.
    Linea(String),
    /// Hito de la comprobación o la instalación de un componente.
    Evento(EventoPreparacion),
    /// Terminó una comprobación de componentes: resumen y error fatal si
    /// faltaba algo que no se pudo instalar.
    ComprobacionTerminada(Resultado<Vec<(Componente, ResultadoComprobacion)>>),
    /// Terminó una consulta de formatos.
    ConsultaTerminada {
        url: String,
        resultado: Resultado<InfoConsulta>,
    },
    /// Empieza el vídeo `actual` de la lista.
    ProgresoLista { actual: usize },
    /// Terminó la descarga (de uno o varios vídeos).
    DescargaTerminada(FinDescarga),
    /// El historial cambió.
    HistorialCambiado,
    /// Versiones instaladas, leídas en un hilo de trabajo.
    Versiones(Vec<VersionInstalada>),
}

/// Fase de la aplicación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fase {
    /// Instalando los componentes que faltan.
    Preparando,
    /// Pantalla principal.
    Principal,
    /// No se puede continuar.
    ErrorFatal(String),
}

/// Estado de la aplicación.
pub struct Aplicacion {
    contexto: Option<Servicio>,
    fase: Fase,
    dialogos_nativos: bool,
    registro_preparacion: Registro,
    registro_descarga: Registro,
    formulario: Formulario,
    descarga: DescargaEnCurso<ControlProceso>,
    /// Control de la consulta en curso, para cancelarla.
    control_consulta: Option<Arc<ControlProceso>>,
    componentes: PanelComponentes,
    historial: Vec<EntradaHistorial>,
    version_nueva: Option<aviso_version_github::AvisoDeVersionNueva>,
    canal_version: Option<Receiver<ResultadoDeVersion>>,
    emisor: Sender<Mensaje>,
    receptor: Receiver<Mensaje>,
}

/// Arranca la comprobación de versión nueva del programa, que anota sus
/// fallos en el registro de errores del servicio.
fn arrancar_aviso_de_version(
    contexto: &(dyn ServicioDeLaInterfaz + Send + Sync),
) -> Option<Receiver<ResultadoDeVersion>> {
    let registro = contexto.registro_de_errores().clone();
    let registrar: aviso_de_version::Registro = Arc::new(move |fallo| {
        registro.anotar_aviso(ORIGEN_AVISO_VERSION, fallo);
    });
    aviso_de_version::arrancar(
        &contexto.configuracion().aviso_de_version,
        crate::VERSION,
        aviso_de_version::consulta_real,
        registrar,
    )
}

impl Aplicacion {
    /// Crea la aplicación y lanza los trabajos de arranque que pida
    /// `arranque`.
    pub fn nueva(contexto: Result<Contexto, Error>, arranque: Arranque) -> Self {
        let servicio = contexto.map(|c| -> Servicio { Arc::new(c) });
        Self::con_servicio(servicio, arranque)
    }

    /// Como [`Aplicacion::nueva`], con cualquier servicio (las pruebas usan
    /// uno simulado).
    pub fn con_servicio(contexto: Result<Servicio, Error>, arranque: Arranque) -> Self {
        let mut aplicacion = Self::sin_servicio(arranque.dialogos_nativos);
        let contexto = match contexto {
            Ok(c) => c,
            Err(e) => {
                aplicacion.fase = Fase::ErrorFatal(e.to_string());
                return aplicacion;
            }
        };
        aplicacion.mostrar_estado_inicial(contexto.as_ref());
        if arranque.aviso_de_version {
            aplicacion.canal_version = arrancar_aviso_de_version(contexto.as_ref());
        }
        let faltan = contexto.faltan_componentes();
        aplicacion.contexto = Some(contexto);
        if arranque.comprobar_al_arrancar {
            if faltan {
                aplicacion.fase = Fase::Preparando;
                aplicacion
                    .registro_preparacion
                    .anotar(textos::COMPROBANDO_DEPENDENCIAS.to_string());
            }
            aplicacion.lanzar_comprobacion(ModoDeComprobacion::Automatica);
        }
        aplicacion
    }

    /// La ventana sin servicio todavía, en la pantalla principal.
    fn sin_servicio(dialogos_nativos: bool) -> Self {
        let (emisor, receptor) = channel();
        Self {
            contexto: None,
            fase: Fase::Principal,
            dialogos_nativos,
            registro_preparacion: Registro::default(),
            registro_descarga: Registro::default(),
            formulario: Formulario::default(),
            descarga: DescargaEnCurso::default(),
            control_consulta: None,
            componentes: PanelComponentes::default(),
            historial: Vec::new(),
            version_nueva: None,
            canal_version: None,
            emisor,
            receptor,
        }
    }

    /// Muestra lo que el servicio ya sabe al arrancar: la carpeta de
    /// destino propuesta, las versiones, el historial y sus avisos.
    fn mostrar_estado_inicial(&mut self, contexto: &(dyn ServicioDeLaInterfaz + Send + Sync)) {
        self.formulario.carpeta_destino = contexto
            .carpeta_destino_inicial()
            .to_string_lossy()
            .to_string();
        self.componentes.versiones = contexto.versiones();
        self.historial = contexto.historial();
        if let Some(aviso) = contexto.aviso_historial() {
            self.registro_descarga.anotar(aviso.to_string());
        }
        // En los dos registros: el de preparación es el que se ve mientras
        // se instalan los componentes o si la preparación falla.
        for aviso in contexto.avisos_de_configuracion() {
            self.registro_preparacion.anotar(aviso.to_string());
            self.registro_descarga.anotar(aviso.to_string());
        }
    }

    /// El registro que se ve ahora: el de preparación mientras se preparan
    /// los componentes y el de descarga en la pantalla principal.
    fn registro_visible(&mut self) -> &mut Registro {
        if self.fase == Fase::Preparando {
            &mut self.registro_preparacion
        } else {
            &mut self.registro_descarga
        }
    }

    /// Anota un hito de la comprobación en el progreso y en el estado del
    /// componente.
    fn atender_evento(&mut self, evento: &EventoPreparacion) {
        let linea = self.componentes.atender_evento(evento);
        self.registro_visible().anotar(linea);
    }

    /// Una línea por componente: lo que se está haciendo con él o, si no se
    /// está haciendo nada, su versión instalada.
    pub fn lineas_de_componentes(&self) -> Vec<String> {
        self.componentes.lineas()
    }

    /// Indica si hay trabajos de fondo cuyo resultado aún no se ve.
    pub fn trabajando(&self) -> bool {
        self.fase == Fase::Preparando
            || self.componentes.comprobando
            || self.formulario.consulta == EstadoConsulta::Consultando
            || self.descargando()
    }

    fn descargando(&self) -> bool {
        self.descarga.en_curso()
    }

    /// Fase de la aplicación.
    pub fn fase(&self) -> &Fase {
        &self.fase
    }

    /// URL escrita.
    pub fn url(&self) -> &str {
        &self.formulario.url
    }

    /// Carpeta de destino escrita (aún sin validar).
    pub fn carpeta_destino(&self) -> &str {
        &self.formulario.carpeta_destino
    }

    /// Propone `carpeta` como destino en lugar de la del servicio (la
    /// inspección la deja dentro de su carpeta autorizada).
    pub fn proponer_carpeta_destino(&mut self, carpeta: &Path) {
        self.formulario.carpeta_destino = carpeta.to_string_lossy().to_string();
    }

    /// Formato elegido.
    pub fn formato(&self) -> EleccionFormato {
        self.formulario.formato
    }

    /// Elige el formato, como los botones de opción de la interfaz.
    pub fn elegir_formato(&mut self, formato: EleccionFormato) {
        self.formulario.formato = formato;
    }

    /// Lo que se sabe de la URL consultada.
    pub fn consulta(&self) -> &EstadoConsulta {
        &self.formulario.consulta
    }

    /// Resolución exacta elegida para un vídeo; `None` es «Mejor».
    pub fn resolucion(&self) -> Option<Resolucion> {
        self.formulario.resolucion
    }

    /// Altura máxima elegida para una lista; `None` es «Mejor».
    pub fn altura_maxima(&self) -> Option<u32> {
        self.formulario.altura_maxima
    }

    /// Estado de la descarga.
    pub fn estado_descarga(&self) -> &EstadoDescarga {
        self.descarga.estado()
    }

    /// Hay una comprobación de componentes en curso.
    pub fn comprobando(&self) -> bool {
        self.componentes.comprobando
    }

    /// Versiones instaladas de los componentes.
    pub fn versiones(&self) -> &[VersionInstalada] {
        &self.componentes.versiones
    }

    /// Entradas del historial.
    pub fn historial(&self) -> &[EntradaHistorial] {
        &self.historial
    }

    /// Se permiten los diálogos nativos.
    pub fn dialogos_nativos(&self) -> bool {
        self.dialogos_nativos
    }

    /// Comprueba (o fuerza) las actualizaciones en un hilo de trabajo.
    fn lanzar_comprobacion(&mut self, modo: ModoDeComprobacion) {
        let Some(contexto) = self.contexto.clone() else {
            return;
        };
        self.componentes.empezar_comprobacion();
        let emisor = self.emisor.clone();
        thread::spawn(move || {
            let emisor_eventos = emisor.clone();
            let para_versiones = Arc::clone(&contexto);
            let resultado = contexto.comprobar_actualizaciones(modo, &mut |evento| {
                let instalado = matches!(evento, EventoPreparacion::Instalado(_));
                let _ = emisor_eventos.send(Mensaje::Evento(evento));
                if instalado {
                    let _ = emisor_eventos.send(Mensaje::Versiones(para_versiones.versiones()));
                }
            });
            // Si la interfaz ya se cerró, no hay a quién avisar.
            let _ = emisor.send(Mensaje::Versiones(contexto.versiones()));
            let _ = emisor.send(Mensaje::ComprobacionTerminada(resultado));
        });
    }

    /// Consulta los formatos o los vídeos de la URL en un hilo de trabajo.
    fn lanzar_consulta(&mut self) {
        let Some(contexto) = self.contexto.clone() else {
            return;
        };
        // El resultado y el progreso de la descarga anterior ya no son de
        // esta dirección. Una descarga en curso no se toca, ni los avisos de
        // antes de la primera descarga.
        if self.descarga.olvidar_el_final() {
            self.registro_descarga.vaciar();
        }
        let Some(url) = self.formulario.empezar_consulta() else {
            return;
        };
        let control = ControlProceso::nuevo();
        self.control_consulta = Some(Arc::clone(&control));
        let emisor = self.emisor.clone();
        thread::spawn(move || {
            let resultado = contexto.consultar(&url, &control);
            let _ = emisor.send(Mensaje::ConsultaTerminada {
                url: url.como_texto().to_string(),
                resultado,
            });
        });
    }

    /// Recoge los mensajes pendientes de los hilos de trabajo.
    fn procesar_mensajes(&mut self) {
        if let Some(canal) = &self.canal_version {
            if let Ok(resultado) = canal.try_recv() {
                self.version_nueva = resultado;
                self.canal_version = None;
            }
        }
        while let Ok(mensaje) = self.receptor.try_recv() {
            self.atender(mensaje);
        }
    }

    pub(crate) fn atender(&mut self, mensaje: Mensaje) {
        match mensaje {
            Mensaje::Linea(linea) => self.registro_visible().anotar(linea),
            Mensaje::Evento(evento) => self.atender_evento(&evento),
            Mensaje::Versiones(versiones) => self.componentes.poner_versiones(versiones),
            Mensaje::ComprobacionTerminada(resultado) => self.terminar_comprobacion(resultado),
            Mensaje::ConsultaTerminada { url, resultado } => {
                self.terminar_consulta(&url, resultado)
            }
            Mensaje::ProgresoLista { actual } => {
                self.descarga.avanzar(actual);
            }
            Mensaje::DescargaTerminada(fin) => self.terminar_descarga(fin),
            Mensaje::HistorialCambiado => {
                if let Some(contexto) = &self.contexto {
                    self.historial = contexto.historial();
                }
            }
        }
    }

    /// Muestra el resultado de la comprobación de componentes y, si se
    /// estaban preparando, pasa a la pantalla principal o al error fatal.
    fn terminar_comprobacion(
        &mut self,
        resultado: Resultado<Vec<(Componente, ResultadoComprobacion)>>,
    ) {
        let (resumen, fatal) = match resultado {
            Ok(resultados) => (self.componentes.describir_resultados(&resultados), None),
            Err(e) => (vec![e.to_string()], Some(e.to_string())),
        };
        // El progreso termina con el resultado de cada componente, no con lo
        // último que se estaba haciendo.
        for linea in &resumen {
            self.registro_visible().anotar(linea.clone());
        }
        self.componentes.terminar_comprobacion(resumen);
        if self.fase == Fase::Preparando {
            self.fase = match fatal {
                Some(e) => Fase::ErrorFatal(e),
                None => {
                    self.registro_preparacion
                        .anotar(textos::TODO_LISTO.to_string());
                    Fase::Principal
                }
            };
        }
    }

    /// Recibe el resultado de la consulta de `url`.
    fn terminar_consulta(&mut self, url: &str, resultado: Resultado<InfoConsulta>) {
        if url == self.formulario.url_consultada {
            self.control_consulta = None;
        }
        let resultado = resultado.map_err(|e| match e {
            Error::Cancelada => textos::CONSULTA_CANCELADA.to_string(),
            e => e.to_string(),
        });
        self.formulario.recibir_consulta(url, resultado);
    }

    /// Anota cómo acabó la descarga y deja la ventana lista para otra.
    fn terminar_descarga(&mut self, fin: FinDescarga) {
        let linea = match &fin {
            FinDescarga::Completada => textos::DESCARGA_COMPLETADA.to_string(),
            FinDescarga::YaDescargada => textos::DESCARGA_YA_EXISTIA.to_string(),
            FinDescarga::Cancelada => textos::DESCARGA_CANCELADA.to_string(),
            FinDescarga::Fallida(motivo) => textos::describir_fallo(motivo),
        };
        self.registro_descarga.anotar(linea);
        self.descarga.terminar(fin);
    }

    /// Lanza la descarga de los trabajos en orden en un hilo de trabajo.
    /// Si la petición no vale (URL, carpeta o lista vacía), muestra el error
    /// y no lanza nada.
    fn iniciar_descarga(&mut self) {
        let Some(preparada) = self.preparar_descarga() else {
            return;
        };
        let emisor = self.emisor.clone();
        thread::spawn(move || {
            let DescargaPreparada {
                contexto,
                carpeta,
                trabajos,
                control,
            } = preparada;
            let estado =
                descargar_en_orden(contexto.as_ref(), &trabajos, &carpeta, &control, &emisor);
            let _ = emisor.send(Mensaje::DescargaTerminada(estado));
        });
    }

    /// Deja la descarga en curso y devuelve lo que necesita el hilo de
    /// trabajo, con el mismo control que usa Detener. Si la petición no
    /// vale, muestra el error y devuelve `None`.
    fn preparar_descarga(&mut self) -> Option<DescargaPreparada> {
        let contexto = self.contexto.clone()?;
        if self.descarga.en_curso() {
            return None;
        }
        self.registro_descarga.vaciar();
        let preparado = CarpetaDestino::nueva(&self.formulario.carpeta_destino)
            .and_then(|carpeta| Ok((carpeta, self.formulario.trabajos()?)));
        let preparado = match preparado {
            Ok((carpeta, trabajos)) => self
                .descarga
                .iniciar(trabajos.len(), ControlProceso::nuevo())
                .map(|control| (carpeta, trabajos, control)),
            Err(e) => Err(e),
        };
        let (carpeta, trabajos, control) = match preparado {
            Ok(listo) => listo,
            Err(e) => {
                self.descarga.rechazar(e);
                return None;
            }
        };
        self.registro_descarga
            .anotar(textos::INICIANDO_DESCARGA.to_string());
        Some(DescargaPreparada {
            contexto,
            carpeta,
            trabajos,
            control,
        })
    }

    /// Detiene la consulta en curso (el botón Cancelar consulta).
    fn cancelar_consulta(&mut self) {
        if let Some(control) = self.control_consulta.clone() {
            self.detener_en_segundo_plano(control);
        }
    }

    /// El botón Detener: el estado pasa a «Deteniendo» al momento y el
    /// proceso se detiene en un hilo de trabajo (en Windows, `taskkill`
    /// tarda).
    fn detener(&mut self) {
        if let Some(control) = self.descarga.pedir_detener() {
            self.detener_en_segundo_plano(control);
        }
    }

    /// Detiene `control` en un hilo de trabajo; si falla, lo anota en el
    /// registro de errores y lo muestra en el progreso.
    fn detener_en_segundo_plano(&self, control: Arc<ControlProceso>) {
        let emisor = self.emisor.clone();
        let registro = self
            .contexto
            .as_ref()
            .map(|c| c.registro_de_errores().clone());
        thread::spawn(move || {
            if let Err(e) = control.detener() {
                if let Some(registro) = &registro {
                    registro.anotar(ORIGEN_INTERFAZ, &e);
                }
                let _ = emisor.send(Mensaje::Linea(e.to_string()));
            }
        });
    }

    /// Abre `carpeta` en el explorador desde un hilo de trabajo.
    fn abrir_carpeta(&self, carpeta: PathBuf) {
        let Some(contexto) = self.contexto.clone() else {
            return;
        };
        let emisor = self.emisor.clone();
        thread::spawn(move || {
            if let Err(e) = contexto.abrir_carpeta(&carpeta) {
                let _ = emisor.send(Mensaje::Linea(e.to_string()));
            }
        });
    }

    /// Borra el historial desde un hilo de trabajo y avisa de que cambió.
    fn borrar_historial(&self) {
        let Some(contexto) = self.contexto.clone() else {
            return;
        };
        let emisor = self.emisor.clone();
        thread::spawn(move || {
            if let Err(e) = contexto.borrar_historial() {
                let _ = emisor.send(Mensaje::Linea(e.to_string()));
            }
            let _ = emisor.send(Mensaje::HistorialCambiado);
        });
    }
}

impl eframe::App for Aplicacion {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.dibujar(ui);
    }
}

mod colores;
mod componentes;
mod formulario;
mod puerto;
mod registro_visible;
mod vistas;

#[cfg(test)]
mod pruebas;
