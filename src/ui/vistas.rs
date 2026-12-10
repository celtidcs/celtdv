//! Dibujo de las pantallas de la ventana. Solo presenta y recoge lo que
//! hace el usuario; las decisiones están en [`super::formulario`] y
//! [`super::componentes`].

use std::path::PathBuf;

use eframe::egui;
use rfd::FileDialog;

use crate::colores_de_estado;
use crate::textos;

use super::colores::{self, Recorte};
use super::{Aplicacion, EleccionFormato, EntradaMarcable, EstadoConsulta, EstadoDescarga, Fase};

/// Identificadores de las zonas con barra de desplazamiento: egui guarda
/// por ellos la posición de cada una entre fotogramas.
pub(super) const ID_DESPLAZAMIENTO_PREPARACION: &str = "preparacion";
pub(super) const ID_DESPLAZAMIENTO_DESCARGA: &str = "descarga";
pub(super) const ID_DESPLAZAMIENTO_PRINCIPAL: &str = "principal";
pub(super) const ID_DESPLAZAMIENTO_LISTA: &str = "lista";
pub(super) const ID_DESPLAZAMIENTO_HISTORIAL: &str = "historial";

/// Alturas máximas de los registros y listas, en puntos.
pub(super) const ALTURA_REGISTRO_PREPARACION: f32 = 350.0;
pub(super) const ALTURA_REGISTRO_DESCARGA: f32 = 180.0;
pub(super) const ALTURA_LISTA_VIDEOS: f32 = 180.0;
pub(super) const ALTURA_HISTORIAL: f32 = 200.0;

/// Anchura reservada al botón «Explorar…» y al de consultar junto a sus
/// campos.
pub(super) const ANCHURA_BOTON_LATERAL: f32 = 150.0;

/// Tamaño mínimo de los botones principales.
pub(super) const TAMANO_BOTON_PRINCIPAL: [f32; 2] = [120.0, 30.0];

/// Separaciones verticales.
pub(super) const SEPARACION_PEQUENA: f32 = 4.0;
pub(super) const SEPARACION: f32 = 8.0;
pub(super) const SEPARACION_GRANDE: f32 = 12.0;

/// Alturas estándar que se ofrecen como máximo para una lista de
/// reproducción (cada vídeo tiene las suyas): las resoluciones habituales
/// de los sitios de vídeo, de 4K a 360p.
pub(super) const ALTURAS_MAXIMAS_LISTA: [u32; 6] = [2160, 1440, 1080, 720, 480, 360];

impl Aplicacion {
    /// Dibuja un fotograma completo. Es la misma función para la ventana y
    /// para la inspección.
    pub fn dibujar(&mut self, ui: &mut egui::Ui) {
        self.procesar_mensajes();
        if self.trabajando() || self.canal_version.is_some() {
            // Los hilos de trabajo no despiertan a egui: se repinta mientras
            // haya trabajo para mostrar su progreso.
            ui.ctx().request_repaint();
        }
        if let Fase::ErrorFatal(error) = &self.fase {
            self.pantalla_error(ui, error);
            return;
        }
        if self.fase == Fase::Preparando {
            self.pantalla_preparacion(ui);
        } else {
            self.pantalla_principal(ui);
        }
    }

    fn pantalla_preparacion(&self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(textos::TITULO);
            ui.separator();
            ui.add_space(SEPARACION);
            ui.label(textos::PREPARANDO);
            ui.add_space(SEPARACION);
            self.registro_preparacion.mostrar(
                ui,
                ALTURA_REGISTRO_PREPARACION,
                ID_DESPLAZAMIENTO_PREPARACION,
            );
        });
    }

    fn pantalla_error(&self, ui: &mut egui::Ui, error: &str) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(textos::titulo_error());
            ui.separator();
            ui.add_space(SEPARACION);
            colores::etiqueta_de_error(ui, error);
            ui.add_space(SEPARACION);
            ui.label(textos::consejo_error());
            ui.add_space(SEPARACION);
            self.registro_preparacion.mostrar(
                ui,
                ALTURA_REGISTRO_PREPARACION,
                ID_DESPLAZAMIENTO_PREPARACION,
            );
        });
    }

    fn pantalla_principal(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(ID_DESPLAZAMIENTO_PRINCIPAL)
                .show(ui, |ui| {
                    self.cabecera(ui);
                    self.campo_url(ui);
                    self.campo_carpeta(ui);
                    self.campo_formato(ui);
                    ui.add_space(SEPARACION_GRANDE);
                    ui.separator();
                    ui.add_space(SEPARACION);
                    self.botones_y_estado(ui);
                    if !self.registro_descarga.esta_vacio() {
                        ui.add_space(SEPARACION);
                        ui.label(textos::ETIQUETA_PROGRESO);
                        self.registro_descarga.mostrar(
                            ui,
                            ALTURA_REGISTRO_DESCARGA,
                            ID_DESPLAZAMIENTO_DESCARGA,
                        );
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
        let mut cancelar = false;
        ui.horizontal(|ui| {
            let campo = ui
                .add(
                    egui::TextEdit::singleline(&mut self.formulario.url)
                        .desired_width(ui.available_width() - ANCHURA_BOTON_LATERAL)
                        .hint_text(textos::EJEMPLO_URL),
                )
                .labelled_by(etiqueta.id);
            let confirmado = campo.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let libre = self.formulario.consulta != EstadoConsulta::Consultando;
            if libre {
                let boton = ui.add_enabled(
                    !self.formulario.url.trim().is_empty(),
                    egui::Button::new(textos::BOTON_CONSULTAR),
                );
                consultar = boton.clicked() || confirmado;
            } else {
                cancelar = ui.button(textos::BOTON_CANCELAR_CONSULTA).clicked();
            }
        });
        if consultar {
            self.lanzar_consulta();
        }
        if cancelar {
            self.cancelar_consulta();
        }
        ui.add_space(SEPARACION);
    }

    fn campo_carpeta(&mut self, ui: &mut egui::Ui) {
        let etiqueta = ui.label(textos::ETIQUETA_CARPETA);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.formulario.carpeta_destino)
                    .desired_width(ui.available_width() - ANCHURA_BOTON_LATERAL),
            )
            .labelled_by(etiqueta.id);
            if ui.button(textos::BOTON_EXPLORAR).clicked() && self.dialogos_nativos {
                if let Some(carpeta) = FileDialog::new()
                    .set_directory(&self.formulario.carpeta_destino)
                    .pick_folder()
                {
                    self.formulario.carpeta_destino = carpeta.to_string_lossy().to_string();
                }
            }
        });
        ui.add_space(SEPARACION);
    }

    fn campo_formato(&mut self, ui: &mut egui::Ui) {
        ui.label(textos::ETIQUETA_FORMATO);
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut self.formulario.formato,
                EleccionFormato::Video,
                textos::OPCION_VIDEO,
            );
            ui.radio_value(
                &mut self.formulario.formato,
                EleccionFormato::Audio,
                textos::OPCION_AUDIO,
            );
        });
        ui.add_space(SEPARACION_PEQUENA);
        let vigente = self.formulario.consulta_vigente();
        match &self.formulario.consulta {
            EstadoConsulta::Consultando => {
                ui.label(textos::CONSULTANDO);
            }
            EstadoConsulta::Fallida(e) => {
                colores::etiqueta_de_error(ui, e);
            }
            EstadoConsulta::Lista { .. } if vigente => self.selector_lista(ui),
            EstadoConsulta::Video { .. } if vigente => self.selector_video(ui),
            _ => {
                if self.formulario.formato == EleccionFormato::Video {
                    ui.label(textos::SIN_CONSULTAR);
                }
            }
        }
    }

    fn selector_video(&mut self, ui: &mut egui::Ui) {
        let EstadoConsulta::Video {
            titulo,
            resoluciones,
        } = &self.formulario.consulta
        else {
            return;
        };
        ui.label(titulo.as_str());
        if self.formulario.formato != EleccionFormato::Video {
            return;
        }
        if resoluciones.is_empty() {
            ui.add(egui::Label::new(textos::SIN_RESOLUCIONES).wrap());
            return;
        }
        let resoluciones = resoluciones.clone();
        let texto_elegido = self
            .formulario
            .resolucion
            .map_or(textos::CALIDAD_MEJOR.to_string(), |r| {
                textos::describir_resolucion(&r)
            });
        egui::ComboBox::from_label(textos::ETIQUETA_RESOLUCION)
            .selected_text(texto_elegido)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.formulario.resolucion, None, textos::CALIDAD_MEJOR);
                for r in resoluciones {
                    ui.selectable_value(
                        &mut self.formulario.resolucion,
                        Some(r),
                        textos::describir_resolucion(&r),
                    );
                }
            });
    }

    fn selector_lista(&mut self, ui: &mut egui::Ui) {
        let EstadoConsulta::Lista { titulo, entradas } = &mut self.formulario.consulta else {
            return;
        };
        ui.label(textos::titulo_lista(titulo, entradas.len()));
        ui.horizontal(|ui| {
            if ui.button(textos::MARCAR_TODOS).clicked() {
                entradas.iter_mut().for_each(|e| e.marcada = true);
            }
            if ui.button(textos::DESMARCAR_TODOS).clicked() {
                entradas.iter_mut().for_each(|e| e.marcada = false);
            }
        });
        egui::ScrollArea::vertical()
            .id_salt(ID_DESPLAZAMIENTO_LISTA)
            .max_height(ALTURA_LISTA_VIDEOS)
            .show(ui, |ui| {
                for EntradaMarcable { entrada, marcada } in entradas.iter_mut() {
                    ui.checkbox(marcada, entrada.titulo.as_str());
                }
            });
        if self.formulario.formato != EleccionFormato::Video {
            return;
        }
        let texto_elegido = self
            .formulario
            .altura_maxima
            .map_or(textos::CALIDAD_MEJOR.to_string(), textos::altura);
        egui::ComboBox::from_label(textos::ETIQUETA_RESOLUCION_MAXIMA)
            .selected_text(texto_elegido)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.formulario.altura_maxima,
                    None,
                    textos::CALIDAD_MEJOR,
                );
                for altura in ALTURAS_MAXIMAS_LISTA {
                    ui.selectable_value(
                        &mut self.formulario.altura_maxima,
                        Some(altura),
                        textos::altura(altura),
                    );
                }
            });
    }

    fn botones_y_estado(&mut self, ui: &mut egui::Ui) {
        let descargando = self.descargando();
        let se_puede_detener = self.descarga.se_puede_detener();
        let puede_descargar = self
            .formulario
            .se_puede_descargar(descargando, self.fase == Fase::Principal);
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
            let estado = self.descarga.estado();
            let Some(tono) = colores_de_estado::tono_del_estado(estado) else {
                return;
            };
            let texto = match estado {
                EstadoDescarga::Completado => textos::ESTADO_COMPLETADO.to_string(),
                EstadoDescarga::YaDescargado => textos::ESTADO_YA_DESCARGADO.to_string(),
                EstadoDescarga::Cancelada => textos::ESTADO_CANCELADA.to_string(),
                EstadoDescarga::Fallido(motivo) => textos::describir_fallo(motivo),
                EstadoDescarga::Descargando { actual, total } if *total > 1 => {
                    textos::progreso_descarga(*actual, *total)
                }
                EstadoDescarga::Descargando { .. } => textos::ESTADO_EN_CURSO.to_string(),
                EstadoDescarga::Deteniendo { .. } => textos::ESTADO_DETENIENDO.to_string(),
                EstadoDescarga::Inactivo => String::new(),
            };
            // En la fila de los botones: un texto largo (un error) se
            // recorta con «…» y está entero en el progreso y al pasar el
            // ratón.
            colores::etiqueta_de_color(ui, &texto, tono, Recorte::Recortar);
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
                if self.componentes.comprobando {
                    ui.label(textos::COMPROBANDO);
                } else if self.componentes.resultado.is_empty() {
                    ui.label(textos::SIN_COMPROBAR_EN_SESION);
                } else {
                    for linea in &self.componentes.resultado {
                        ui.add(egui::Label::new(linea.as_str()).wrap());
                    }
                }
                buscar = ui
                    .add_enabled(
                        !self.componentes.comprobando && !self.descargando(),
                        egui::Button::new(textos::BOTON_BUSCAR_ACTUALIZACIONES),
                    )
                    .clicked();
            });
        if buscar {
            self.lanzar_comprobacion(crate::instalador::ModoDeComprobacion::Forzada);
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
                    .id_salt(ID_DESPLAZAMIENTO_HISTORIAL)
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
        if let Some(carpeta) = abrir {
            self.abrir_carpeta(carpeta);
        }
        if borrar {
            self.borrar_historial();
        }
    }
}
