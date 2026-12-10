//! Único módulo del programa que conecta la biblioteca inspeccion-egui.
//!
//! Copiado del módulo `inspeccion` del ejemplo de referencia de la
//! biblioteca y adaptado a CeltDV. Con `--inspeccion --carpeta <ruta>` el
//! programa no abre ventana: ejecuta la interfaz real ([`Aplicacion::dibujar`])
//! en una sesión sin ventana y atiende peticiones JSON, una por línea, por la
//! entrada y la salida estándar. El protocolo está en el README de
//! `bibliotecas/inspeccion-egui`.
//!
//! En la inspección:
//! - los diálogos nativos (elegir carpeta) están desactivados;
//! - los datos portables (configuración, historial, binarios, cachés y
//!   registro) van a la subcarpeta [`SUBCARPETA_DE_DATOS`] de la carpeta
//!   autorizada, como si el ejecutable estuviera allí;
//! - la carpeta de destino que se propone para las descargas es
//!   [`SUBCARPETA_DE_DESCARGAS`], dentro de esa subcarpeta, y no la carpeta
//!   «Descargas» del usuario ni la de `carpeta_destino_inicial`: nada sale
//!   de la carpeta autorizada sin que se escriba otra carpeta en el campo;
//! - no se comprueban los componentes ni la versión nueva al arrancar (no
//!   se sale a la red sin que se pida); el botón «Buscar actualizaciones» y
//!   las descargas sí salen a la red si se pulsan.

use std::path::Path;
use std::time::Duration;

use eframe::egui;
use inspeccion_egui::{
    bucle, AplicacionInspeccionable, CarpetaConfinada, CodigoDeFallo, Fallo, Sesion,
    UltimoFotograma,
};
use serde_json::{json, Value};

use crate::servicio::Contexto;
use crate::textos;
use crate::ui::{Aplicacion, Arranque, EleccionFormato, EstadoConsulta, EstadoDescarga, Fase};

/// Argumento que pide el modo de inspección.
pub const ARGUMENTO_DE_INSPECCION: &str = "--inspeccion";

/// Argumento que precede a la carpeta autorizada para escribir.
pub const ARGUMENTO_DE_LA_CARPETA: &str = "--carpeta";

/// Tamaño de la pantalla simulada al empezar: el de la ventana.
pub const TAMANO_DE_LA_PANTALLA: egui::Vec2 =
    egui::vec2(crate::ui::TAMANO_VENTANA[0], crate::ui::TAMANO_VENTANA[1]);

/// Subcarpeta de la carpeta autorizada donde van los datos portables.
pub const SUBCARPETA_DE_DATOS: &str = "celtdv-inspeccion";

/// Subcarpeta de [`SUBCARPETA_DE_DATOS`] que se propone como destino de las
/// descargas, para que tampoco ellas salgan de la carpeta autorizada.
pub const SUBCARPETA_DE_DESCARGAS: &str = "descargas";

/// Nombre con que se simula el ejecutable dentro de la subcarpeta; solo
/// sirve para situar en ella la configuración y los datos.
const EJECUTABLE_SIMULADO: &str = crate::identidad::NOMBRE_TECNICO;

/// Acción propia: elige el formato (`{"accion":"elegir_formato","formato":"audio"}`).
pub const ACCION_ELEGIR_FORMATO: &str = "elegir_formato";

/// Valores de `formato` de [`ACCION_ELEGIR_FORMATO`].
const FORMATO_VIDEO: &str = "video";
const FORMATO_AUDIO: &str = "audio";

/// Tope de espera a los trabajos de fondo: una comprobación de componentes
/// o una descarga pueden tardar minutos (el paquete de ffmpeg ronda los
/// 190 MB); se da el mismo margen que la espera total de un paquete por
/// defecto, 30 minutos.
const TIEMPO_MAXIMO_HASTA_EL_REPOSO: Duration = Duration::from_secs(1800);

/// Códigos de salida (los de la referencia).
const SALIDA_CORRECTA: i32 = 0;
const SALIDA_FALLO_DE_ENTRADA_O_SALIDA: i32 = 1;
const SALIDA_ARGUMENTOS_NO_VALIDOS: i32 = 2;

/// Si los argumentos del proceso piden la inspección.
pub fn pedida(argumentos: &[String]) -> bool {
    argumentos
        .iter()
        .any(|argumento| argumento == ARGUMENTO_DE_INSPECCION)
}

/// La carpeta autorizada que dicen los argumentos.
///
/// # Errores
/// `argumentos_no_validos` si falta la carpeta; los de
/// [`CarpetaConfinada::nueva`] si no existe o no es una carpeta.
pub fn carpeta_de(argumentos: &[String]) -> Result<CarpetaConfinada, Fallo> {
    let valor = argumentos
        .iter()
        .position(|argumento| argumento == ARGUMENTO_DE_LA_CARPETA)
        .and_then(|posicion| argumentos.get(posicion + 1))
        .ok_or_else(|| {
            Fallo::nuevo(
                CodigoDeFallo::ArgumentosNoValidos,
                textos::falta_la_carpeta_de_inspeccion(ARGUMENTO_DE_LA_CARPETA),
            )
        })?;
    CarpetaConfinada::nueva(Path::new(valor))
}

/// La aplicación de CeltDV vista por la inspección.
pub struct Adaptador {
    app: Aplicacion,
}

impl Adaptador {
    /// Envuelve la aplicación para atenderla por el protocolo.
    pub fn nuevo(app: Aplicacion) -> Self {
        Self { app }
    }

    /// La aplicación inspeccionada, para las pruebas.
    #[cfg(test)]
    pub fn app(&self) -> &Aplicacion {
        &self.app
    }
}

fn nombre_fase(fase: &Fase) -> &'static str {
    match fase {
        Fase::Preparando => "preparando",
        Fase::Principal => "principal",
        Fase::ErrorFatal(_) => "error",
    }
}

fn nombre_formato(formato: EleccionFormato) -> &'static str {
    match formato {
        EleccionFormato::Video => FORMATO_VIDEO,
        EleccionFormato::Audio => FORMATO_AUDIO,
    }
}

fn estado_consulta(consulta: &EstadoConsulta) -> Value {
    match consulta {
        EstadoConsulta::Ninguna => json!({ "tipo": "ninguna" }),
        EstadoConsulta::Consultando => json!({ "tipo": "consultando" }),
        EstadoConsulta::Fallida(e) => json!({ "tipo": "fallida", "error": e }),
        EstadoConsulta::Video {
            titulo,
            resoluciones,
        } => json!({
            "tipo": "video",
            "titulo": titulo,
            "resoluciones": resoluciones
                .iter()
                .map(textos::describir_resolucion)
                .collect::<Vec<_>>(),
        }),
        EstadoConsulta::Lista { titulo, entradas } => json!({
            "tipo": "lista",
            "titulo": titulo,
            "videos": entradas.len(),
            "marcados": entradas.iter().filter(|e| e.marcada).count(),
        }),
    }
}

fn estado_descarga(descarga: &EstadoDescarga) -> Value {
    match descarga {
        EstadoDescarga::Inactivo => json!({ "estado": "inactivo" }),
        EstadoDescarga::Descargando { actual, total } => {
            json!({ "estado": "descargando", "actual": actual, "total": total })
        }
        EstadoDescarga::Deteniendo { actual, total } => {
            json!({ "estado": "deteniendo", "actual": actual, "total": total })
        }
        EstadoDescarga::Completado => json!({ "estado": "completado" }),
        EstadoDescarga::YaDescargado => json!({ "estado": "ya_descargado" }),
        EstadoDescarga::Cancelada => json!({ "estado": "cancelada" }),
        EstadoDescarga::Fallido(motivo) => {
            json!({ "estado": "fallido", "error": crate::textos::describir_fallo(motivo) })
        }
    }
}

impl AplicacionInspeccionable for Adaptador {
    fn fotograma(&mut self, ui: &mut egui::Ui) {
        self.app.dibujar(ui);
    }

    /// Campos estables: `fase`, `url`, `carpeta_destino`, `formato`,
    /// `consulta`, `resolucion`, `altura_maxima`, `descarga`,
    /// `comprobando`, `versiones`, `historial` (número de entradas) y
    /// `dialogos_nativos`.
    fn estado_propio(&self, _ultimo: &UltimoFotograma) -> Value {
        let app = &self.app;
        json!({
            "fase": nombre_fase(app.fase()),
            "url": app.url(),
            "carpeta_destino": app.carpeta_destino(),
            "formato": nombre_formato(app.formato()),
            "consulta": estado_consulta(app.consulta()),
            "resolucion": app.resolucion().as_ref().map(textos::describir_resolucion),
            "altura_maxima": app.altura_maxima(),
            "descarga": estado_descarga(app.estado_descarga()),
            "comprobando": app.comprobando(),
            "versiones": app.lineas_de_componentes(),
            "historial": app.historial().len(),
            "dialogos_nativos": app.dialogos_nativos(),
        })
    }

    fn accion_propia(&mut self, nombre: &str, datos: &Value) -> Option<Result<Value, Fallo>> {
        match nombre {
            ACCION_ELEGIR_FORMATO => Some(self.elegir_formato(datos)),
            _ => None,
        }
    }

    fn trabajos_pendientes(&self) -> bool {
        self.app.trabajando()
    }

    fn titulo_de_la_ventana(&self) -> Option<String> {
        Some(textos::TITULO.to_string())
    }

    fn tiempo_maximo_hasta_el_reposo(&self) -> Duration {
        TIEMPO_MAXIMO_HASTA_EL_REPOSO
    }
}

impl Adaptador {
    fn elegir_formato(&mut self, datos: &Value) -> Result<Value, Fallo> {
        let formato = match datos.get("formato").and_then(Value::as_str) {
            Some(FORMATO_VIDEO) => EleccionFormato::Video,
            Some(FORMATO_AUDIO) => EleccionFormato::Audio,
            otro => {
                return Err(Fallo::nuevo(
                    CodigoDeFallo::ValorFueraDeRango,
                    textos::formato_de_inspeccion_no_valido(FORMATO_VIDEO, FORMATO_AUDIO, otro),
                ))
            }
        };
        self.app.elegir_formato(formato);
        Ok(json!({ "formato": nombre_formato(formato) }))
    }
}

/// Crea la aplicación con sus datos en la subcarpeta de la carpeta
/// autorizada, sin diálogos nativos ni trabajos de arranque.
pub fn aplicacion_en(carpeta: &CarpetaConfinada) -> Aplicacion {
    let subcarpeta = carpeta.raiz().join(SUBCARPETA_DE_DATOS);
    let descargas = subcarpeta.join(SUBCARPETA_DE_DESCARGAS);
    let contexto = std::fs::create_dir_all(&descargas)
        .map_err(|origen| crate::errores::Error::CrearCarpeta {
            ruta: descargas.clone(),
            origen,
        })
        .and_then(|()| Contexto::desde_ejecutable(&subcarpeta.join(EJECUTABLE_SIMULADO)));
    let mut app = Aplicacion::nueva(contexto, Arranque::INSPECCION);
    // Sin el prefijo extendido que trae la carpeta autorizada en Windows.
    app.proponer_carpeta_destino(&crate::rutas::sin_prefijo_extendido(&descargas));
    app
}

/// Una sesión de inspección sobre la aplicación, con su carpeta autorizada.
pub fn sesion(carpeta: CarpetaConfinada) -> Sesion<Adaptador> {
    let app = aplicacion_en(&carpeta);
    Sesion::nueva(
        egui::Context::default(),
        Adaptador::nuevo(app),
        TAMANO_DE_LA_PANTALLA,
        Some(carpeta),
    )
}

/// Atiende el protocolo por la entrada y la salida estándar hasta el final.
///
/// # Devuelve
/// El código de salida del proceso. Un fallo de arranque se describe en
/// JSON por la salida de errores.
pub fn ejecutar(argumentos: &[String]) -> i32 {
    let carpeta = match carpeta_de(argumentos) {
        Ok(carpeta) => carpeta,
        Err(fallo) => {
            eprintln!("{}", fallo.a_json());
            return SALIDA_ARGUMENTOS_NO_VALIDOS;
        }
    };
    let mut sesion = sesion(carpeta);
    let entrada = std::io::stdin().lock();
    let salida = std::io::stdout().lock();
    match bucle::atender(entrada, salida, &mut sesion) {
        Ok(()) => SALIDA_CORRECTA,
        Err(error) => {
            eprintln!("{}", textos::fallo_de_la_inspeccion(&error));
            SALIDA_FALLO_DE_ENTRADA_O_SALIDA
        }
    }
}

#[cfg(test)]
mod pruebas;
