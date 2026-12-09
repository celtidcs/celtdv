//! Interfaz gráfica con egui (eframe).
//!
//! Solo presenta y recoge datos: toda operación pasa por
//! [`crate::servicio::Contexto`] y se ejecuta en hilos de trabajo para no
//! bloquear el hilo de la interfaz. Los textos salen de [`crate::textos`].
//!
//! [`Aplicacion::dibujar`] es la única función de dibujo: la llama la
//! ventana de eframe y, sin ventana, la inspección ([`crate::inspeccion`]).

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use eframe::egui;
use rfd::FileDialog;

use crate::argumentos::{Calidad, Formato, PeticionDescarga, Resolucion, UrlVideo};
use crate::aviso_de_version::{self, ResultadoDeVersion};
use crate::carpeta_destino::CarpetaDestino;
use crate::descarga_en_curso::DescargaEnCurso;
use crate::errores::{Error, Resultado};
pub use crate::estado_descarga::EstadoDescarga;
use crate::estado_descarga::FinDescarga;
use crate::formatos::{EntradaLista, InfoConsulta};
use crate::historial::{EntradaHistorial, ResultadoDescarga};
use crate::icono;
use crate::instalador::EventoPreparacion;
use crate::lista_descargas::{self, PuertoDescarga};
use crate::plataforma::Componente;
use crate::proceso::{ControlProceso, LineaSalida, ReceptorLineas};
use crate::registro;
use crate::servicio::{segundos_unix_ahora, Contexto, VersionInstalada};
use crate::textos;

/// Identificador de la aplicación para el escritorio: el app_id de
/// Wayland (`xdg_toplevel.set_app_id`) y la clase de la ventana en X11. El
/// escritorio busca el icono en el archivo `<identificador>.desktop`, que
/// lleva el paquete de Linux
/// (https://specifications.freedesktop.org/desktop-entry-spec/latest/).
pub const ID_DE_LA_APLICACION: &str = "CeltDV";

/// Tamaño inicial de la ventana en puntos lógicos.
pub const TAMANO_VENTANA: [f32; 2] = [720.0, 760.0];

/// Alturas máximas de los registros y listas, en puntos.
const ALTURA_REGISTRO_PREPARACION: f32 = 350.0;
const ALTURA_REGISTRO_DESCARGA: f32 = 180.0;
const ALTURA_LISTA_VIDEOS: f32 = 180.0;
const ALTURA_HISTORIAL: f32 = 200.0;

/// Anchura reservada al botón «Explorar…» y al de consultar junto a sus
/// campos.
const ANCHURA_BOTON_LATERAL: f32 = 150.0;

/// Tamaño mínimo de los botones principales.
const TAMANO_BOTON_PRINCIPAL: [f32; 2] = [120.0, 30.0];

/// Separaciones verticales.
const SEPARACION_PEQUENA: f32 = 4.0;
const SEPARACION: f32 = 8.0;
const SEPARACION_GRANDE: f32 = 12.0;

/// Líneas máximas que se conservan en cada registro visible, para que una
/// descarga larga no haga crecer la memoria sin límite.
const LINEAS_MAXIMAS_REGISTRO: usize = 2000;

/// Alturas estándar que se ofrecen como máximo para una lista de
/// reproducción (cada vídeo tiene las suyas): las resoluciones habituales
/// de los sitios de vídeo, de 4K a 360p.
const ALTURAS_MAXIMAS_LISTA: [u32; 6] = [2160, 1440, 1080, 720, 480, 360];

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
            .with_title(textos::TITULO)
            .with_app_id(ID_DE_LA_APLICACION)
            .with_icon(Arc::new(icono_ventana))
            .with_resizable(true),
        ..Default::default()
    };
    eframe::run_native(
        textos::TITULO,
        opciones,
        Box::new(|_cc| Ok(Box::new(Aplicacion::nueva(contexto, Arranque::NORMAL)))),
    )
}

/// Tipo de salida elegido en la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EleccionFormato {
    /// Vídeo, en mkv.
    Video,
    /// Audio mp3.
    Audio,
}

/// Mensajes de los hilos de trabajo hacia la interfaz.
pub(crate) enum Mensaje {
    /// Línea para el registro visible.
    Linea(String),
    /// Hito de la comprobación o la instalación de un componente.
    Evento(EventoPreparacion),
    /// Terminó una comprobación de componentes: resumen y error fatal si
    /// faltaba algo que no se pudo instalar.
    ComprobacionTerminada {
        resumen: Vec<String>,
        fatal: Option<String>,
    },
    /// Terminó una consulta de formatos.
    ConsultaTerminada {
        url: String,
        resultado: Result<InfoConsulta, String>,
    },
    /// Empieza el vídeo `actual` de la lista.
    ProgresoLista { actual: usize },
    /// Terminó la descarga (de uno o varios vídeos).
    DescargaTerminada(FinDescarga),
    /// El historial cambió.
    HistorialCambiado,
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

/// Lo que se sabe de la URL escrita.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoConsulta {
    /// No se ha consultado.
    Ninguna,
    /// Consulta en curso.
    Consultando,
    /// Un vídeo y sus resoluciones reales.
    Video {
        titulo: String,
        resoluciones: Vec<Resolucion>,
    },
    /// Una lista y sus vídeos, cada uno con su casilla.
    Lista {
        titulo: String,
        entradas: Vec<(EntradaLista, bool)>,
    },
    /// La consulta falló.
    Fallida(String),
}

/// Registro de líneas con tope.
#[derive(Default)]
pub struct Registro(Vec<String>);

impl Registro {
    fn anotar(&mut self, linea: String) {
        if self.0.len() >= LINEAS_MAXIMAS_REGISTRO {
            self.0.remove(0);
        }
        self.0.push(linea);
    }

    fn vaciar(&mut self) {
        self.0.clear();
    }

    fn mostrar(&self, ui: &mut egui::Ui, altura: f32, id: &str) {
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(altura)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                // Las líneas largas, como las rutas, se parten dentro del
                // ancho de la ventana.
                for linea in &self.0 {
                    ui.add(egui::Label::new(egui::RichText::new(linea).monospace()).wrap());
                }
            });
    }

    /// Líneas guardadas.
    pub fn lineas(&self) -> &[String] {
        &self.0
    }
}

/// Estado de la aplicación.
pub struct Aplicacion {
    contexto: Option<Arc<Contexto>>,
    fase: Fase,
    dialogos_nativos: bool,
    registro_preparacion: Registro,
    registro_descarga: Registro,
    url: String,
    carpeta_destino: String,
    formato: EleccionFormato,
    consulta: EstadoConsulta,
    /// URL a la que corresponde `consulta`.
    url_consultada: String,
    /// Resolución exacta elegida para un vídeo; `None` es «Mejor».
    resolucion: Option<Resolucion>,
    /// Altura máxima para una lista; `None` es «Mejor».
    altura_maxima: Option<u32>,
    descarga: DescargaEnCurso<ControlProceso>,
    comprobando: bool,
    resultado_comprobacion: Vec<String>,
    versiones: Vec<VersionInstalada>,
    /// Lo que se está haciendo ahora con cada componente, mientras se
    /// comprueba o se instala.
    en_curso: Vec<(Componente, String)>,
    historial: Vec<EntradaHistorial>,
    version_nueva: Option<aviso_version_github::AvisoDeVersionNueva>,
    canal_version: Option<Receiver<ResultadoDeVersion>>,
    emisor: Sender<Mensaje>,
    receptor: Receiver<Mensaje>,
}

impl Aplicacion {
    /// Crea la aplicación y lanza los trabajos de arranque que pida
    /// `arranque`.
    pub fn nueva(contexto: Result<Contexto, Error>, arranque: Arranque) -> Self {
        let (emisor, receptor) = channel();
        let mut aplicacion = Self {
            contexto: None,
            fase: Fase::Principal,
            dialogos_nativos: arranque.dialogos_nativos,
            registro_preparacion: Registro::default(),
            registro_descarga: Registro::default(),
            url: String::new(),
            carpeta_destino: String::new(),
            formato: EleccionFormato::Video,
            consulta: EstadoConsulta::Ninguna,
            url_consultada: String::new(),
            resolucion: None,
            altura_maxima: None,
            descarga: DescargaEnCurso::default(),
            comprobando: false,
            resultado_comprobacion: Vec::new(),
            versiones: Vec::new(),
            en_curso: Vec::new(),
            historial: Vec::new(),
            version_nueva: None,
            canal_version: None,
            emisor,
            receptor,
        };
        let contexto = match contexto {
            Ok(c) => Arc::new(c),
            Err(e) => {
                aplicacion.fase = Fase::ErrorFatal(e.to_string());
                return aplicacion;
            }
        };
        aplicacion.carpeta_destino = contexto
            .carpeta_destino_inicial()
            .to_string_lossy()
            .to_string();
        aplicacion.versiones = contexto.versiones();
        aplicacion.historial = contexto.historial();
        if let Some(aviso) = contexto.aviso_historial() {
            aplicacion.registro_descarga.anotar(aviso.to_string());
        }
        // En los dos registros: el de preparación es el que se ve mientras
        // se instalan los componentes o si la preparación falla.
        for aviso in contexto.avisos_de_configuracion() {
            aplicacion.registro_preparacion.anotar(aviso.to_string());
            aplicacion.registro_descarga.anotar(aviso.to_string());
        }
        if arranque.aviso_de_version {
            let carpeta_registro = contexto.carpetas().registro().to_path_buf();
            let registrar: aviso_de_version::Registro = Arc::new(move |fallo| {
                registro::anotar_aviso(&carpeta_registro, ORIGEN_AVISO_VERSION, fallo);
            });
            aplicacion.canal_version = aviso_de_version::arrancar(
                &contexto.configuracion().aviso_de_version,
                crate::VERSION,
                aviso_de_version::consulta_real,
                registrar,
            );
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
            aplicacion.lanzar_comprobacion(false);
        }
        aplicacion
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
        let linea = textos::describir_evento(evento);
        let componente = evento.componente();
        self.en_curso.retain(|(c, _)| *c != componente);
        if let EventoPreparacion::Instalado(_) = evento {
            if let Some(contexto) = &self.contexto {
                self.versiones = contexto.versiones();
            }
        } else {
            self.en_curso.push((componente, linea.clone()));
        }
        self.registro_visible().anotar(linea);
    }

    /// Una línea por componente: lo que se está haciendo con él o, si no se
    /// está haciendo nada, su versión instalada.
    pub fn lineas_de_componentes(&self) -> Vec<String> {
        self.versiones
            .iter()
            .map(|v| {
                self.en_curso
                    .iter()
                    .find(|(c, _)| *c == v.componente)
                    .map_or_else(
                        || textos::describir_version(v),
                        |(_, linea)| linea.trim().to_string(),
                    )
            })
            .collect()
    }

    /// Indica si hay trabajos de fondo cuyo resultado aún no se ve.
    pub fn trabajando(&self) -> bool {
        self.fase == Fase::Preparando
            || self.comprobando
            || self.consulta == EstadoConsulta::Consultando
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
        &self.url
    }

    /// Carpeta de destino escrita (aún sin validar).
    pub fn carpeta_destino(&self) -> &str {
        &self.carpeta_destino
    }

    /// Formato elegido.
    pub fn formato(&self) -> EleccionFormato {
        self.formato
    }

    /// Elige el formato, como los botones de opción de la interfaz.
    pub fn elegir_formato(&mut self, formato: EleccionFormato) {
        self.formato = formato;
    }

    /// Lo que se sabe de la URL consultada.
    pub fn consulta(&self) -> &EstadoConsulta {
        &self.consulta
    }

    /// Resolución exacta elegida para un vídeo; `None` es «Mejor».
    pub fn resolucion(&self) -> Option<Resolucion> {
        self.resolucion
    }

    /// Altura máxima elegida para una lista; `None` es «Mejor».
    pub fn altura_maxima(&self) -> Option<u32> {
        self.altura_maxima
    }

    /// Estado de la descarga.
    pub fn estado_descarga(&self) -> &EstadoDescarga {
        self.descarga.estado()
    }

    /// Hay una comprobación de componentes en curso.
    pub fn comprobando(&self) -> bool {
        self.comprobando
    }

    /// Versiones instaladas de los componentes.
    pub fn versiones(&self) -> &[VersionInstalada] {
        &self.versiones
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
    fn lanzar_comprobacion(&mut self, forzar: bool) {
        let Some(contexto) = self.contexto.clone() else {
            return;
        };
        self.comprobando = true;
        let emisor = self.emisor.clone();
        thread::spawn(move || {
            let emisor_eventos = emisor.clone();
            let resultado = contexto.comprobar_actualizaciones(forzar, &mut |evento| {
                let _ = emisor_eventos.send(Mensaje::Evento(evento));
            });
            let mensaje = match resultado {
                Ok(resultados) => Mensaje::ComprobacionTerminada {
                    resumen: resultados
                        .iter()
                        .map(|(c, r)| textos::describir_comprobacion(*c, r))
                        .collect(),
                    fatal: None,
                },
                Err(e) => Mensaje::ComprobacionTerminada {
                    resumen: vec![e.to_string()],
                    fatal: Some(e.to_string()),
                },
            };
            // Si la interfaz ya se cerró, no hay a quién avisar.
            let _ = emisor.send(mensaje);
        });
    }

    /// Consulta los formatos o los vídeos de la URL en un hilo de trabajo.
    fn lanzar_consulta(&mut self) {
        let Some(contexto) = self.contexto.clone() else {
            return;
        };
        let url = match UrlVideo::nueva(&self.url) {
            Ok(url) => url,
            Err(e) => {
                self.consulta = EstadoConsulta::Fallida(e.to_string());
                return;
            }
        };
        self.consulta = EstadoConsulta::Consultando;
        self.url_consultada = url.como_texto().to_string();
        self.resolucion = None;
        let emisor = self.emisor.clone();
        thread::spawn(move || {
            let resultado = contexto.consultar(&url).map_err(|e| e.to_string());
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
            Mensaje::ComprobacionTerminada { resumen, fatal } => {
                self.comprobando = false;
                self.en_curso.clear();
                // El progreso termina con el resultado de cada componente,
                // no con lo último que se estaba haciendo.
                for linea in &resumen {
                    self.registro_visible().anotar(linea.clone());
                }
                self.resultado_comprobacion = resumen;
                if let Some(contexto) = &self.contexto {
                    self.versiones = contexto.versiones();
                }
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
            Mensaje::ConsultaTerminada { url, resultado } if url == self.url_consultada => {
                self.consulta = match resultado {
                    Ok(InfoConsulta::Video {
                        titulo,
                        resoluciones,
                    }) => EstadoConsulta::Video {
                        titulo,
                        resoluciones,
                    },
                    Ok(InfoConsulta::Lista { titulo, entradas }) => EstadoConsulta::Lista {
                        titulo,
                        entradas: entradas.into_iter().map(|e| (e, true)).collect(),
                    },
                    Err(e) => EstadoConsulta::Fallida(e),
                };
            }
            // Respuesta de una URL anterior: ya no interesa.
            Mensaje::ConsultaTerminada { .. } => {}
            Mensaje::ProgresoLista { actual } => {
                self.descarga.avanzar(actual);
            }
            Mensaje::DescargaTerminada(fin) => {
                let linea = match &fin {
                    FinDescarga::Completada => textos::DESCARGA_COMPLETADA.to_string(),
                    FinDescarga::Cancelada => textos::DESCARGA_CANCELADA.to_string(),
                    FinDescarga::Fallida(e) => e.clone(),
                };
                self.registro_descarga.anotar(linea);
                self.descarga.terminar(fin);
            }
            Mensaje::HistorialCambiado => {
                if let Some(contexto) = &self.contexto {
                    self.historial = contexto.historial();
                }
            }
        }
    }

    /// Calidad pedida para un vídeo suelto.
    fn calidad_video(&self) -> Calidad {
        let consultada = self.url.trim() == self.url_consultada;
        match (consultada, self.resolucion) {
            (true, Some(r)) => Calidad::Exacta(r),
            _ => Calidad::Mejor,
        }
    }

    /// Los trabajos de descarga: los vídeos marcados de la lista consultada
    /// o la URL escrita.
    fn trabajos_de_descarga(&self) -> Result<Vec<Trabajo>, Error> {
        let audio = self.formato == EleccionFormato::Audio;
        if let (EstadoConsulta::Lista { entradas, .. }, true) =
            (&self.consulta, self.url.trim() == self.url_consultada)
        {
            let formato = if audio {
                Formato::Audio
            } else {
                Formato::Video(self.altura_maxima.map_or(Calidad::Mejor, Calidad::Maxima))
            };
            return Ok(entradas
                .iter()
                .filter(|(_, marcada)| *marcada)
                .map(|(e, _)| (e.url.clone(), e.titulo.clone(), formato))
                .collect());
        }
        let url = UrlVideo::nueva(&self.url)?;
        // El título consultado solo vale si la URL es la que se consultó; si
        // se cambió después, el historial guarda la URL escrita.
        let titulo = match (&self.consulta, url.como_texto() == self.url_consultada) {
            (EstadoConsulta::Video { titulo, .. }, true) => titulo.clone(),
            _ => url.como_texto().to_string(),
        };
        let formato = if audio {
            Formato::Audio
        } else {
            Formato::Video(self.calidad_video())
        };
        Ok(vec![(url, titulo, formato)])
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
            let estado = descargar_en_orden(&contexto, &trabajos, &carpeta, &control, &emisor);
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
        let preparado = CarpetaDestino::nueva(&self.carpeta_destino)
            .and_then(|carpeta| Ok((carpeta, self.trabajos_de_descarga()?)));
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
                self.descarga.rechazar(textos::estado_error(&e));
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

    fn detener(&mut self) {
        if let Err(e) = self.descarga.detener() {
            self.registro_descarga.anotar(e.to_string());
            if let Some(contexto) = &self.contexto {
                registro::anotar(contexto.carpetas().registro(), ORIGEN_INTERFAZ, &e);
            }
        }
    }

    /// Dibuja un fotograma completo. Es la misma función para la ventana y
    /// para la inspección.
    pub fn dibujar(&mut self, ui: &mut egui::Ui) {
        self.procesar_mensajes();
        if self.trabajando() || self.canal_version.is_some() {
            // Los hilos de trabajo no despiertan a egui: se repinta mientras
            // haya trabajo para mostrar su progreso.
            ui.ctx().request_repaint();
        }
        match self.fase.clone() {
            Fase::Preparando => self.pantalla_preparacion(ui),
            Fase::ErrorFatal(error) => self.pantalla_error(ui, &error),
            Fase::Principal => self.pantalla_principal(ui),
        }
    }

    fn pantalla_preparacion(&self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(textos::TITULO);
            ui.separator();
            ui.add_space(SEPARACION);
            ui.label(textos::PREPARANDO);
            ui.add_space(SEPARACION);
            self.registro_preparacion
                .mostrar(ui, ALTURA_REGISTRO_PREPARACION, "preparacion");
        });
    }

    fn pantalla_error(&self, ui: &mut egui::Ui, error: &str) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(textos::TITULO_ERROR);
            ui.separator();
            ui.add_space(SEPARACION);
            ui.add(egui::Label::new(egui::RichText::new(error).color(egui::Color32::RED)).wrap());
            ui.add_space(SEPARACION);
            ui.label(textos::CONSEJO_ERROR);
            ui.add_space(SEPARACION);
            self.registro_preparacion
                .mostrar(ui, ALTURA_REGISTRO_PREPARACION, "preparacion");
        });
    }

    fn pantalla_principal(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("principal")
                .show(ui, |ui| {
                    self.cabecera(ui);
                    self.campo_url(ui);
                    self.campo_carpeta(ui);
                    self.campo_formato(ui);
                    ui.add_space(SEPARACION_GRANDE);
                    ui.separator();
                    ui.add_space(SEPARACION);
                    self.botones_y_estado(ui);
                    if !self.registro_descarga.lineas().is_empty() {
                        ui.add_space(SEPARACION);
                        ui.label(textos::ETIQUETA_PROGRESO);
                        self.registro_descarga
                            .mostrar(ui, ALTURA_REGISTRO_DESCARGA, "descarga");
                    }
                    ui.add_space(SEPARACION);
                    self.apartado_componentes(ui);
                    self.apartado_historial(ui);
                });
        });
    }

    fn cabecera(&self, ui: &mut egui::Ui) {
        ui.heading(textos::TITULO);
        ui.label(textos::SUBTITULO);
        if let Some(aviso) = &self.version_nueva {
            ui.horizontal(|ui| {
                ui.label(textos::version_nueva(&aviso.version));
                // El enlace solo se abre si el usuario lo pulsa.
                ui.hyperlink_to(textos::VER_VERSION_NUEVA, &aviso.enlace);
            });
        }
        ui.separator();
        ui.add_space(SEPARACION);
    }

    fn campo_url(&mut self, ui: &mut egui::Ui) {
        let etiqueta = ui.label(textos::ETIQUETA_URL);
        let mut consultar = false;
        ui.horizontal(|ui| {
            let campo = ui
                .add(
                    egui::TextEdit::singleline(&mut self.url)
                        .desired_width(ui.available_width() - ANCHURA_BOTON_LATERAL)
                        .hint_text(textos::EJEMPLO_URL),
                )
                .labelled_by(etiqueta.id);
            let confirmado = campo.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let libre = self.consulta != EstadoConsulta::Consultando;
            let boton = ui.add_enabled(
                libre && !self.url.trim().is_empty(),
                egui::Button::new(textos::BOTON_CONSULTAR),
            );
            consultar = libre && (boton.clicked() || confirmado);
        });
        if consultar {
            self.lanzar_consulta();
        }
        ui.add_space(SEPARACION);
    }

    fn campo_carpeta(&mut self, ui: &mut egui::Ui) {
        let etiqueta = ui.label(textos::ETIQUETA_CARPETA);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.carpeta_destino)
                    .desired_width(ui.available_width() - ANCHURA_BOTON_LATERAL),
            )
            .labelled_by(etiqueta.id);
            if ui.button(textos::BOTON_EXPLORAR).clicked() && self.dialogos_nativos {
                if let Some(carpeta) = FileDialog::new()
                    .set_directory(&self.carpeta_destino)
                    .pick_folder()
                {
                    self.carpeta_destino = carpeta.to_string_lossy().to_string();
                }
            }
        });
        ui.add_space(SEPARACION);
    }

    fn campo_formato(&mut self, ui: &mut egui::Ui) {
        ui.label(textos::ETIQUETA_FORMATO);
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut self.formato,
                EleccionFormato::Video,
                textos::OPCION_VIDEO,
            );
            ui.radio_value(
                &mut self.formato,
                EleccionFormato::Audio,
                textos::OPCION_AUDIO,
            );
        });
        ui.add_space(SEPARACION_PEQUENA);
        let vigente = self.url.trim() == self.url_consultada;
        match &self.consulta {
            EstadoConsulta::Consultando => {
                ui.label(textos::CONSULTANDO);
            }
            EstadoConsulta::Fallida(e) => {
                ui.add(egui::Label::new(egui::RichText::new(e).color(egui::Color32::RED)).wrap());
            }
            EstadoConsulta::Lista { .. } if vigente => self.selector_lista(ui),
            EstadoConsulta::Video { .. } if vigente => self.selector_video(ui),
            _ => {
                if self.formato == EleccionFormato::Video {
                    ui.label(textos::SIN_CONSULTAR);
                }
            }
        }
    }

    fn selector_video(&mut self, ui: &mut egui::Ui) {
        let EstadoConsulta::Video {
            titulo,
            resoluciones,
        } = &self.consulta
        else {
            return;
        };
        ui.label(titulo.as_str());
        if self.formato != EleccionFormato::Video {
            return;
        }
        let resoluciones = resoluciones.clone();
        let texto_elegido = self
            .resolucion
            .map_or(textos::CALIDAD_MEJOR.to_string(), |r| {
                textos::describir_resolucion(&r)
            });
        egui::ComboBox::from_label(textos::ETIQUETA_RESOLUCION)
            .selected_text(texto_elegido)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.resolucion, None, textos::CALIDAD_MEJOR);
                for r in resoluciones {
                    ui.selectable_value(
                        &mut self.resolucion,
                        Some(r),
                        textos::describir_resolucion(&r),
                    );
                }
            });
    }

    fn selector_lista(&mut self, ui: &mut egui::Ui) {
        let EstadoConsulta::Lista { titulo, entradas } = &mut self.consulta else {
            return;
        };
        ui.label(textos::titulo_lista(titulo, entradas.len()));
        ui.horizontal(|ui| {
            if ui.button(textos::MARCAR_TODOS).clicked() {
                entradas.iter_mut().for_each(|(_, m)| *m = true);
            }
            if ui.button(textos::DESMARCAR_TODOS).clicked() {
                entradas.iter_mut().for_each(|(_, m)| *m = false);
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("lista")
            .max_height(ALTURA_LISTA_VIDEOS)
            .show(ui, |ui| {
                for (entrada, marcada) in entradas.iter_mut() {
                    ui.checkbox(marcada, entrada.titulo.as_str());
                }
            });
        if self.formato != EleccionFormato::Video {
            return;
        }
        let texto_elegido = self
            .altura_maxima
            .map_or(textos::CALIDAD_MEJOR.to_string(), textos::altura);
        egui::ComboBox::from_label(textos::ETIQUETA_RESOLUCION_MAXIMA)
            .selected_text(texto_elegido)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.altura_maxima, None, textos::CALIDAD_MEJOR);
                for altura in ALTURAS_MAXIMAS_LISTA {
                    ui.selectable_value(
                        &mut self.altura_maxima,
                        Some(altura),
                        textos::altura(altura),
                    );
                }
            });
    }

    fn botones_y_estado(&mut self, ui: &mut egui::Ui) {
        let descargando = self.descargando();
        let se_puede_detener = self.descarga.se_puede_detener();
        let puede_descargar = !descargando
            && self.fase == Fase::Principal
            && self.consulta != EstadoConsulta::Consultando
            && !self.url.trim().is_empty();
        ui.horizontal(|ui| {
            let etiqueta = if descargando {
                textos::BOTON_DESCARGANDO
            } else {
                textos::BOTON_DESCARGAR
            };
            let boton = egui::Button::new(etiqueta).min_size(TAMANO_BOTON_PRINCIPAL.into());
            if ui.add_enabled(puede_descargar, boton).clicked() {
                self.iniciar_descarga();
            }
            let detener =
                egui::Button::new(textos::BOTON_DETENER).min_size(TAMANO_BOTON_PRINCIPAL.into());
            if ui.add_enabled(se_puede_detener, detener).clicked() {
                self.detener();
            }
            ui.add_space(SEPARACION_GRANDE);
            match self.descarga.estado() {
                EstadoDescarga::Completado => {
                    ui.colored_label(egui::Color32::GREEN, textos::ESTADO_COMPLETADO);
                }
                EstadoDescarga::Cancelada => {
                    ui.colored_label(egui::Color32::YELLOW, textos::ESTADO_CANCELADA);
                }
                EstadoDescarga::Fallido(e) => {
                    // En la fila de los botones: se recorta con «…» y el
                    // texto entero está en el progreso y al pasar el ratón.
                    ui.add(
                        egui::Label::new(egui::RichText::new(e).color(egui::Color32::RED))
                            .truncate(),
                    )
                    .on_hover_text(e);
                }
                EstadoDescarga::Descargando { actual, total } if *total > 1 => {
                    ui.colored_label(
                        egui::Color32::YELLOW,
                        textos::progreso_descarga(*actual, *total),
                    );
                }
                EstadoDescarga::Descargando { .. } => {
                    ui.colored_label(egui::Color32::YELLOW, textos::ESTADO_EN_CURSO);
                }
                EstadoDescarga::Deteniendo { .. } => {
                    ui.colored_label(egui::Color32::YELLOW, textos::ESTADO_DETENIENDO);
                }
                EstadoDescarga::Inactivo => {}
            }
        });
    }

    fn apartado_componentes(&mut self, ui: &mut egui::Ui) {
        let mut buscar = false;
        egui::CollapsingHeader::new(textos::TITULO_COMPONENTES)
            .default_open(true)
            .show(ui, |ui| {
                for linea in self.lineas_de_componentes() {
                    ui.add(egui::Label::new(linea).wrap());
                }
                ui.add_space(SEPARACION_PEQUENA);
                ui.label(textos::ETIQUETA_ULTIMA_COMPROBACION);
                if self.comprobando {
                    ui.label(textos::COMPROBANDO);
                } else if self.resultado_comprobacion.is_empty() {
                    ui.label(textos::SIN_COMPROBAR_EN_SESION);
                } else {
                    for linea in &self.resultado_comprobacion {
                        ui.add(egui::Label::new(linea.as_str()).wrap());
                    }
                }
                buscar = ui
                    .add_enabled(
                        !self.comprobando && !self.descargando(),
                        egui::Button::new(textos::BOTON_BUSCAR_ACTUALIZACIONES),
                    )
                    .clicked();
            });
        if buscar {
            self.lanzar_comprobacion(true);
        }
    }

    fn apartado_historial(&mut self, ui: &mut egui::Ui) {
        let mut abrir: Option<PathBuf> = None;
        let mut borrar = false;
        egui::CollapsingHeader::new(textos::TITULO_HISTORIAL)
            .default_open(false)
            .show(ui, |ui| {
                if self.historial.is_empty() {
                    ui.label(textos::HISTORIAL_VACIO);
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt("historial")
                    .max_height(ALTURA_HISTORIAL)
                    .show(ui, |ui| {
                        for (i, entrada) in self.historial.iter().enumerate().rev() {
                            ui.push_id(i, |ui| {
                                ui.horizontal(|ui| {
                                    if ui.button(textos::BOTON_ABRIR_CARPETA).clicked() {
                                        abrir = Some(entrada.carpeta.clone());
                                    }
                                    // Recortada con «…» al ancho que queda
                                    // junto al botón; entera al pasar el ratón.
                                    let linea = textos::linea_historial(entrada);
                                    ui.add(egui::Label::new(linea.as_str()).truncate())
                                        .on_hover_text(linea);
                                });
                            });
                        }
                    });
                borrar = ui.button(textos::BOTON_BORRAR_HISTORIAL).clicked();
            });
        let Some(contexto) = self.contexto.clone() else {
            return;
        };
        if let Some(carpeta) = abrir {
            if let Err(e) = contexto.abrir_carpeta(&carpeta) {
                self.registro_descarga.anotar(e.to_string());
            }
        }
        if borrar {
            if let Err(e) = contexto.borrar_historial() {
                self.registro_descarga.anotar(e.to_string());
            }
            self.historial = contexto.historial();
        }
    }
}

/// Un vídeo de la lista: URL, título y formato.
type Trabajo = (UrlVideo, String, Formato);

/// Lo que el hilo de trabajo necesita para descargar. `control` es el que
/// guarda la descarga en curso, para que Detener llegue al proceso.
struct DescargaPreparada {
    contexto: Arc<Contexto>,
    carpeta: CarpetaDestino,
    trabajos: Vec<Trabajo>,
    control: Arc<ControlProceso>,
}

/// Descarga los trabajos en orden con `control` (ver
/// [`lista_descargas::recorrer_con_control`]) y devuelve el estado final.
fn descargar_en_orden(
    contexto: &Contexto,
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
struct PuertoInterfaz<'a> {
    contexto: &'a Contexto,
    carpeta: &'a CarpetaDestino,
    emisor: &'a Sender<Mensaje>,
}

impl PuertoDescarga<Trabajo, ControlProceso> for PuertoInterfaz<'_> {
    fn empezar(&mut self, posicion: usize, total: usize, (_, titulo, _): &Trabajo) {
        let _ = self
            .emisor
            .send(Mensaje::ProgresoLista { actual: posicion });
        if total > 1 {
            let _ = self.emisor.send(Mensaje::Linea(textos::progreso_lista(
                posicion, total, titulo,
            )));
        }
    }

    fn descargar(
        &mut self,
        (url, _, formato): &Trabajo,
        control: &ControlProceso,
    ) -> Resultado<Vec<PathBuf>> {
        let peticion = PeticionDescarga {
            url: url.clone(),
            carpeta_destino: self.carpeta.clone(),
            formato: *formato,
        };
        let emisor_lineas = self.emisor.clone();
        let receptor: ReceptorLineas = Arc::new(move |linea: LineaSalida| {
            let _ = emisor_lineas.send(Mensaje::Linea(textos::describir_linea(&linea)));
        });
        self.contexto.descargar(&peticion, receptor, control)
    }

    fn anotar(
        &mut self,
        (url, titulo, formato): &Trabajo,
        archivos: Vec<PathBuf>,
        resultado: ResultadoDescarga,
    ) {
        let entrada = EntradaHistorial {
            fecha: segundos_unix_ahora(),
            titulo: titulo.clone(),
            url: url.como_texto().to_string(),
            formato: textos::describir_formato(formato),
            carpeta: self.carpeta.ruta().to_path_buf(),
            archivos,
            resultado,
        };
        // Si el historial no se puede guardar, el servicio ya lo anotó en el
        // registro; la descarga sigue siendo válida.
        let _ = self.contexto.anotar_historial(entrada);
        let _ = self.emisor.send(Mensaje::HistorialCambiado);
    }
}

impl eframe::App for Aplicacion {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.dibujar(ui);
    }
}

#[cfg(test)]
mod pruebas;
