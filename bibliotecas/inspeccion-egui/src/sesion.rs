//! # Una sesión de inspección
//!
//! Lleva el contexto de `egui`, la aplicación, el reloj simulado, la pantalla y lo que salió del
//! último fotograma. Atiende cada petición: la convierte en fotogramas de eventos, los ejecuta y
//! compone la respuesta con el estado resultante. No lee ni escribe la entrada y la salida
//! estándar: eso lo hace [`crate::bucle`].

use super::eventos::{self, Fotograma};
use super::peticion::{self, Avance, Destino, Orden};
use super::{accesibilidad, captura, pintado, png, texturas::Texturas};
use super::{AplicacionInspeccionable, CarpetaConfinada, CodigoDeFallo, Fallo, UltimoFotograma};
use serde_json::{json, Value};

/// Duración simulada de un fotograma, en segundos: sesenta por segundo, el `predicted_dt` que
/// `egui::RawInput` trae por omisión.
pub(crate) const DURACION_DEL_FOTOGRAMA: f32 = 1.0 / 60.0;

/// Fotogramas que se ejecutan al empezar, antes de la primera petición.
///
/// Las ventanas de `egui` necesitan un primer pase para medirse y un segundo para colocarse; con
/// dos, el primer estado ya describe la pantalla como la vería una persona.
const FOTOGRAMAS_INICIALES: usize = 2;

/// Pausa real entre fotogramas mientras se espera a los trabajos de fondo, para cederles el
/// procesador en lugar de girar en vacío.
const PAUSA_MIENTRAS_HAY_TRABAJOS: std::time::Duration = std::time::Duration::from_millis(5);

/// Fotogramas que se dejan correr después de pedir que un control se desplace a la vista: en el
/// primero el panel con desplazamiento aplica lo pedido y en el segundo se dibuja ya desplazado,
/// así que el último fotograma dice dónde ha quedado el control.
const FOTOGRAMAS_PARA_QUE_SE_VEA: usize = 2;

/// Color con que empieza una captura, antes de pintar nada encima: negro opaco, como el búfer
/// que limpia `eframe` cuando la aplicación no elige otro.
const FONDO_DE_LA_CAPTURA: egui::Color32 = egui::Color32::BLACK;

/// Una sesión de inspección sobre una aplicación concreta.
pub struct Sesion<A: AplicacionInspeccionable> {
    /// El contexto de `egui`, propio de la sesión.
    ctx: egui::Context,
    /// La aplicación inspeccionada.
    app: A,
    /// Tamaño de la pantalla simulada, en puntos.
    tamano: egui::Vec2,
    /// Reloj simulado, en segundos desde el arranque.
    tiempo: f64,
    /// Fotogramas ejecutados.
    fotogramas: u64,
    /// Última posición conocida del puntero.
    puntero: Option<egui::Pos2>,
    /// Lo que salió del último fotograma.
    ultimo: UltimoFotograma,
    /// Las texturas vivas, para las capturas.
    texturas: Texturas,
    /// El último título pedido con `ViewportCommand::Title`.
    titulo_ordenado: Option<String>,
    /// Dónde se pueden escribir las capturas.
    carpeta: Option<CarpetaConfinada>,
    /// Si se pidió salir.
    terminada: bool,
}

impl<A: AplicacionInspeccionable> Sesion<A> {
    /// Empieza una sesión y ejecuta los fotogramas iniciales.
    ///
    /// # Parámetros
    /// - `ctx`: el contexto en el que se construyó la aplicación; se le activa AccessKit.
    /// - `app`: la aplicación.
    /// - `tamano`: tamaño inicial de la pantalla, en puntos.
    /// - `carpeta`: dónde se pueden escribir capturas; sin carpeta, solo van en la respuesta.
    pub fn nueva(
        ctx: egui::Context,
        app: A,
        tamano: egui::Vec2,
        carpeta: Option<CarpetaConfinada>,
    ) -> Self {
        ctx.enable_accesskit();
        let mut sesion = Self {
            ctx,
            app,
            tamano,
            tiempo: 0.0,
            fotogramas: 0,
            puntero: None,
            ultimo: UltimoFotograma::default(),
            texturas: Texturas::default(),
            titulo_ordenado: None,
            carpeta,
            terminada: false,
        };
        sesion.reproducir(eventos::vacios(FOTOGRAMAS_INICIALES));
        sesion
    }

    /// Si se pidió salir.
    pub fn terminada(&self) -> bool {
        self.terminada
    }

    /// La aplicación inspeccionada.
    pub fn app(&self) -> &A {
        &self.app
    }

    /// Atiende una línea del protocolo y devuelve la respuesta.
    ///
    /// Nunca falla: una línea que no se entiende recibe una respuesta de fallo y la sesión sigue.
    pub fn atender(&mut self, linea: &str) -> Value {
        let peticion = match peticion::leer_peticion(linea) {
            Ok(peticion) => peticion,
            Err(fallo) => {
                return json!({
                    "ok": false,
                    "referencia": peticion::referencia_de(linea),
                    "error": fallo.a_json(),
                })
            }
        };
        let salir = matches!(peticion.orden, Orden::Salir);
        match self.ejecutar(peticion.orden) {
            // La de salir es la última respuesta y no lleva el estado: tiene que caber en la
            // tubería de salida aunque nadie la lea, o el proceso no podría terminar de escribirla.
            Ok(resultado) if salir => json!({
                "ok": true,
                "referencia": peticion.referencia,
                "resultado": resultado,
            }),
            Ok(resultado) => json!({
                "ok": true,
                "referencia": peticion.referencia,
                "resultado": resultado,
                "estado": self.estado(),
            }),
            Err(fallo) => json!({
                "ok": false,
                "referencia": peticion.referencia,
                "error": fallo.a_json(),
                "estado": self.estado(),
            }),
        }
    }

    /// Ejecuta una orden y devuelve su resultado propio, sin el estado.
    fn ejecutar(&mut self, orden: Orden) -> Result<Value, Fallo> {
        match orden {
            Orden::Estado => Ok(Value::Null),
            Orden::Clic {
                destino,
                boton,
                veces,
            } => {
                let punto = self.resolver(&destino)?;
                self.reproducir(eventos::clic(punto, boton, veces));
                Ok(json!({ "punto": punto_a_json(punto) }))
            }
            Orden::MoverPuntero { destino } => {
                let punto = self.resolver(&destino)?;
                self.reproducir(eventos::mover(punto));
                Ok(json!({ "punto": punto_a_json(punto) }))
            }
            Orden::PasarPorEncima { destino, segundos } => {
                let punto = self.resolver(&destino)?;
                self.reproducir(eventos::pasar_por_encima(punto, fotogramas_para(segundos)));
                Ok(json!({ "punto": punto_a_json(punto) }))
            }
            Orden::Arrastrar {
                desde,
                hasta,
                pasos,
                boton,
            } => {
                let inicio = self.resolver(&desde)?;
                let fin = self.resolver(&hasta)?;
                self.reproducir(eventos::arrastre(inicio, fin, pasos, boton));
                Ok(json!({ "desde": punto_a_json(inicio), "hasta": punto_a_json(fin) }))
            }
            Orden::Tecla {
                tecla,
                modificadores,
            } => {
                self.reproducir(eventos::tecla(tecla, modificadores));
                Ok(Value::Null)
            }
            Orden::Escribir { texto } => {
                self.reproducir(eventos::escritura(&texto));
                Ok(Value::Null)
            }
            Orden::Rueda {
                destino,
                desplazamiento,
            } => {
                let punto = destino.map(|d| self.resolver(&d)).transpose()?;
                self.reproducir(eventos::rueda(punto, desplazamiento));
                Ok(Value::Null)
            }
            Orden::TamanoPantalla { tamano } => {
                self.tamano = tamano;
                self.reproducir(eventos::vacios(FOTOGRAMAS_INICIALES));
                Ok(Value::Null)
            }
            Orden::Avanzar(Avance::Fotogramas(cuantos)) => {
                self.reproducir(eventos::vacios(cuantos as usize));
                Ok(json!({ "fotogramas": cuantos }))
            }
            Orden::Avanzar(Avance::HastaReposo) => {
                let ejecutados = self.avanzar_hasta_el_reposo()?;
                Ok(json!({ "fotogramas": ejecutados }))
            }
            Orden::Esperar { segundos } => {
                let cuantos = fotogramas_para(segundos);
                self.reproducir(eventos::vacios(cuantos));
                Ok(json!({ "fotogramas": cuantos }))
            }
            Orden::Captura { archivo } => self.captura(archivo.as_deref()),
            Orden::Salir => {
                self.terminada = true;
                Ok(Value::Null)
            }
            Orden::Propia { nombre, datos } => {
                let resultado = self.app.accion_propia(&nombre, &datos).ok_or_else(|| {
                    Fallo::nuevo(
                        CodigoDeFallo::AccionDesconocida,
                        format!("la acción «{nombre}» no existe"),
                    )
                })??;
                self.avanzar_hasta_el_reposo()?;
                Ok(resultado)
            }
        }
    }

    /// Ejecuta una secuencia de fotogramas, cada uno con sus eventos.
    fn reproducir(&mut self, fotogramas: Vec<Fotograma>) {
        for eventos in fotogramas {
            self.fotograma(eventos);
        }
    }

    /// Ejecuta un fotograma con los eventos dados y guarda lo que sale de él.
    fn fotograma(&mut self, eventos: Fotograma) {
        for evento in &eventos {
            if let egui::Event::PointerMoved(posicion) = evento {
                self.puntero = Some(*posicion);
            }
        }
        self.tiempo += f64::from(DURACION_DEL_FOTOGRAMA);
        let entrada = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.tamano)),
            time: Some(self.tiempo),
            predicted_dt: DURACION_DEL_FOTOGRAMA,
            events: eventos,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut salida = self.ctx.run_ui(entrada, |ui| app.fotograma(ui));
        self.texturas
            .aplicar(std::mem::take(&mut salida.textures_delta));
        for orden in salida
            .viewport_output
            .values()
            .flat_map(|vista| vista.commands.iter())
        {
            if let egui::ViewportCommand::Title(titulo) = orden {
                self.titulo_ordenado = Some(titulo.clone());
            }
        }
        let zonas_emergentes: Vec<egui::Rect> = self.ctx.memory(|memoria| {
            memoria
                .areas()
                .visible_layer_ids()
                .into_iter()
                .filter(|capa| capa.order == egui::Order::Tooltip)
                .filter_map(|capa| memoria.area_rect(capa.id))
                .collect()
        });
        self.ultimo = UltimoFotograma::nuevo(
            salida.shapes,
            salida.platform_output.accesskit_update,
            salida.pixels_per_point,
            zonas_emergentes,
        );
        self.fotogramas += 1;
    }

    /// Avanza hasta que la aplicación no tenga trabajos de fondo pendientes.
    ///
    /// Ejecuta al menos un fotograma, para que se vea lo que acaba de pedirse.
    ///
    /// # Errores
    /// [`CodigoDeFallo::TiempoAgotado`] si pasa el tope de la aplicación
    /// ([`AplicacionInspeccionable::tiempo_maximo_hasta_el_reposo`]).
    fn avanzar_hasta_el_reposo(&mut self) -> Result<u64, Fallo> {
        let inicio = std::time::Instant::now();
        let tope = self.app.tiempo_maximo_hasta_el_reposo();
        let mut ejecutados = 0;
        loop {
            self.fotograma(Vec::new());
            ejecutados += 1;
            if !self.app.trabajos_pendientes() {
                // Uno más, para que el resultado recogido en este fotograma quede pintado.
                self.fotograma(Vec::new());
                return Ok(ejecutados + 1);
            }
            if inicio.elapsed() > tope {
                return Err(Fallo::nuevo(
                    CodigoDeFallo::TiempoAgotado,
                    format!("siguen trabajos pendientes tras {} ms", tope.as_millis()),
                ));
            }
            std::thread::sleep(PAUSA_MIENTRAS_HAY_TRABAJOS);
        }
    }

    /// El árbol de accesibilidad aplanado del último fotograma.
    fn nodos(&self) -> Vec<accesibilidad::NodoAccesible> {
        self.ultimo
            .arbol()
            .map(accesibilidad::aplanar)
            .unwrap_or_default()
    }

    /// Convierte un destino en un punto de la pantalla, mirando el último fotograma.
    ///
    /// # Errores
    /// [`CodigoDeFallo::ElementoNoEncontrado`] si el elemento no está o no tiene rectángulo.
    fn resolver(&mut self, destino: &Destino) -> Result<egui::Pos2, Fallo> {
        let no_esta = |que: String| {
            Fallo::nuevo(
                CodigoDeFallo::ElementoNoEncontrado,
                format!("{que} no está en el último fotograma"),
            )
        };
        let nodos = self.nodos();
        let nodo = match destino {
            Destino::Punto(punto) => return Ok(*punto),
            Destino::Texto(buscado) => {
                let textos = pintado::textos_pintados(self.ultimo.formas());
                return pintado::centro_del_texto(&textos, buscado)
                    .ok_or_else(|| no_esta(format!("ningún texto contiene «{buscado}»")));
            }
            Destino::Nodo(id) => accesibilidad::por_id(&nodos, *id)
                .ok_or_else(|| no_esta(format!("el elemento {id}")))?,
            Destino::Etiqueta(etiqueta) => {
                accesibilidad::por_etiqueta(&nodos, |texto| texto == etiqueta)
                    .ok_or_else(|| no_esta(format!("la etiqueta «{etiqueta}»")))?
            }
            Destino::EtiquetaQueContiene(parte) => {
                accesibilidad::por_etiqueta(&nodos, |texto| texto.contains(parte.as_str()))
                    .ok_or_else(|| no_esta(format!("una etiqueta con «{parte}»")))?
            }
        };
        if nodo.rect.is_none() {
            return Err(no_esta(format!("el rectángulo del elemento {}", nodo.id)));
        }
        let id = nodo.id;
        if let Some(punto) = centro_de_lo_visible(&self.ctx, self.tamano, id) {
            return Ok(punto);
        }
        // No se ve nada de él, porque un panel con desplazamiento lo deja fuera: se le pide a
        // `egui` que lo desplace a la vista, como haría un lector de pantalla, y se vuelve a mirar.
        self.fotograma(eventos::pedir_que_se_vea(id));
        self.reproducir(eventos::vacios(FOTOGRAMAS_PARA_QUE_SE_VEA));
        centro_de_lo_visible(&self.ctx, self.tamano, id).ok_or_else(|| {
            Fallo::nuevo(
                CodigoDeFallo::ElementoFueraDeLaVista,
                format!("el elemento {id} no se ve y no se pudo desplazar hasta él"),
            )
        })
    }

    /// Lo visible del último fotograma, en JSON.
    pub(crate) fn estado(&self) -> Value {
        let nodos = self.nodos();
        let foco = self.ultimo.arbol().map(|arbol| arbol.focus.0);
        let textos = pintado::textos_pintados(self.ultimo.formas());
        let titulo = self
            .titulo_ordenado
            .clone()
            .or_else(|| self.app.titulo_de_la_ventana());
        json!({
            "fotograma": self.fotogramas,
            "tiempo": self.tiempo,
            "pantalla": { "ancho": self.tamano.x, "alto": self.tamano.y },
            "puntero": self.puntero.map(punto_a_json),
            "titulo_de_la_ventana": titulo,
            "accesibilidad": accesibilidad::a_json(&nodos, foco),
            "textos": pintado::a_json(&textos),
            "emergentes": pintado::textos_dentro_de(&textos, self.ultimo.zonas_emergentes()),
            "trabajos_pendientes": self.app.trabajos_pendientes(),
            "aplicacion": self.app.estado_propio(&self.ultimo),
        })
    }

    /// Pinta la pantalla del último fotograma por software.
    pub(crate) fn imagen_de_la_pantalla(&self) -> super::texturas::Imagen {
        let escala = self.ultimo.pixeles_por_punto().max(f32::MIN_POSITIVE);
        let primitivas = self.ctx.tessellate(self.ultimo.formas().to_vec(), escala);
        let ancho = (self.tamano.x * escala).round() as usize;
        let alto = (self.tamano.y * escala).round() as usize;
        captura::pintar(
            &primitivas,
            &self.texturas,
            ancho,
            alto,
            escala,
            FONDO_DE_LA_CAPTURA,
        )
    }

    /// La captura en PNG: en la respuesta, en Base64, o en un archivo de la carpeta autorizada.
    fn captura(&self, archivo: Option<&str>) -> Result<Value, Fallo> {
        let imagen = self.imagen_de_la_pantalla();
        let (ancho, alto) = (imagen.ancho() as u32, imagen.alto() as u32);
        let bytes = png::codificar_png(ancho, alto, &imagen.rgba());
        let Some(archivo) = archivo else {
            return Ok(json!({ "ancho": ancho, "alto": alto, "png_base64": png::base64(&bytes) }));
        };
        let carpeta = self.carpeta.as_ref().ok_or_else(|| {
            Fallo::nuevo(
                CodigoDeFallo::RutaNoPermitida,
                "esta sesión no tiene carpeta autorizada para escribir",
            )
        })?;
        carpeta.escribir(archivo, &bytes)?;
        Ok(json!({ "ancho": ancho, "alto": alto, "archivo": archivo, "bytes": bytes.len() }))
    }
}

/// El centro de la parte del control `id` que se vio en el último fotograma de `ctx`, en una
/// pantalla de `tamano` puntos.
///
/// Al terminar cada fotograma, `egui` deja en `prev_pass` los controles que acaba de dibujar,
/// cada uno con su rectángulo recortado por lo que lo contiene (`interact_rect`). El
/// identificador del nodo de accesibilidad es el valor del `egui::Id` del control.
///
/// # Devuelve
/// `None` si no se ve nada de él o si `egui` no lo registró como control.
fn centro_de_lo_visible(ctx: &egui::Context, tamano: egui::Vec2, id: u64) -> Option<egui::Pos2> {
    let pantalla = egui::Rect::from_min_size(egui::Pos2::ZERO, tamano);
    let recortado = ctx.viewport(|vista| {
        vista
            .prev_pass
            .widgets
            .layers()
            .flat_map(|(_, controles)| controles.iter())
            .find(|control| control.id.value() == id)
            .map(|control| control.interact_rect)
    })?;
    accesibilidad::centro_visible(recortado, pantalla)
}

/// Cuántos fotogramas cubren `segundos` del reloj simulado.
fn fotogramas_para(segundos: f64) -> usize {
    (segundos / f64::from(DURACION_DEL_FOTOGRAMA))
        .ceil()
        .max(1.0) as usize
}

/// Un punto en JSON.
fn punto_a_json(punto: egui::Pos2) -> Value {
    json!({ "x": super::redondear(punto.x), "y": super::redondear(punto.y) })
}
