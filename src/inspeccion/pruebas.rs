//! Las siete pruebas mínimas de la integración de inspeccion-egui (N10),
//! numeradas como en la norma, más la de los datos portables. Hablan con la
//! aplicación real por el protocolo, en memoria, dentro de carpetas
//! temporales propias, sin ventana ni red.

use eframe::egui;
use serde_json::{json, Value};

use super::{Adaptador, ACCION_ELEGIR_FORMATO, SUBCARPETA_DE_DATOS};
use crate::config::NOMBRE_ARCHIVO_CONFIGURACION;
use crate::textos;
use crate::ui::EleccionFormato;
use inspeccion_egui::{bucle, Sesion};

/// Lo más que ocupa la respuesta a salir: una línea corta, sin el estado.
const TOPE_DE_LA_RESPUESTA_A_SALIR: usize = 512;

fn carpeta() -> tempfile::TempDir {
    tempfile::tempdir().expect("carpeta temporal")
}

fn argumentos(carpeta: &tempfile::TempDir) -> Vec<String> {
    vec![
        "celtdv".to_string(),
        super::ARGUMENTO_DE_INSPECCION.to_string(),
        super::ARGUMENTO_DE_LA_CARPETA.to_string(),
        carpeta.path().display().to_string(),
    ]
}

fn sesion_en(carpeta: &tempfile::TempDir) -> Sesion<Adaptador> {
    let autorizada = super::carpeta_de(&argumentos(carpeta)).expect("carpeta válida");
    super::sesion(autorizada)
}

fn conversar(sesion: &mut Sesion<Adaptador>, peticiones: &[Value]) -> Vec<Value> {
    let entrada: String = peticiones.iter().map(|p| format!("{p}\n")).collect();
    let mut salida = Vec::new();
    bucle::atender(entrada.as_bytes(), &mut salida, sesion).expect("bucle");
    String::from_utf8(salida)
        .expect("salida UTF-8")
        .lines()
        .map(|linea| serde_json::from_str(linea).expect("respuesta JSON"))
        .collect()
}

fn codigo(respuesta: &Value) -> &str {
    respuesta["error"]["codigo"]
        .as_str()
        .unwrap_or("sin código")
}

/// Caso 1: los argumentos piden la inspección y exigen la carpeta.
#[test]
fn n1_los_argumentos_piden_la_inspeccion_y_exigen_la_carpeta() {
    let c = carpeta();
    assert!(super::pedida(&argumentos(&c)));
    assert!(!super::pedida(&["celtdv".to_string()]));
    let sin_carpeta = [
        "celtdv".to_string(),
        super::ARGUMENTO_DE_INSPECCION.to_string(),
    ];
    let fallo = super::carpeta_de(&sin_carpeta).expect_err("sin carpeta");
    assert_eq!(fallo.a_json()["codigo"], "argumentos_no_validos");
}

/// Caso 2: el estado describe la aplicación real y lo que solo ella sabe.
#[test]
fn n2_el_estado_describe_la_aplicacion() {
    let c = carpeta();
    let mut sesion = sesion_en(&c);
    let respuestas = conversar(&mut sesion, &[json!({"accion":"estado"})]);
    let estado = &respuestas[0]["estado"];
    let nodos = estado["accesibilidad"]["nodos"].as_array().expect("nodos");
    assert!(
        nodos
            .iter()
            .any(|n| n["etiqueta"] == textos::BOTON_CONSULTAR),
        "falta el botón de consultar: {estado}"
    );
    assert_eq!(estado["aplicacion"]["fase"], "principal");
    assert_eq!(estado["aplicacion"]["formato"], "video");
    assert_eq!(estado["aplicacion"]["dialogos_nativos"], false);
    assert_eq!(estado["titulo_de_la_ventana"], textos::TITULO);
}

/// Caso 3: un clic por etiqueta cambia la aplicación; «Explorar…» no abre
/// ningún diálogo (la sesión sigue respondiendo).
#[test]
fn n3_un_clic_por_etiqueta_cambia_la_aplicacion() {
    let c = carpeta();
    let mut sesion = sesion_en(&c);
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","etiqueta":textos::OPCION_AUDIO}),
            json!({"accion":"clic","etiqueta":textos::BOTON_EXPLORAR}),
        ],
    );
    assert_eq!(respuestas[0]["ok"], true, "{}", respuestas[0]);
    assert_eq!(respuestas[0]["estado"]["aplicacion"]["formato"], "audio");
    assert_eq!(sesion.app().app().formato(), EleccionFormato::Audio);
    assert_eq!(respuestas[1]["ok"], true, "{}", respuestas[1]);
}

/// Caso 4: tras pulsar el campo de la URL, lo escrito llega a la aplicación.
#[test]
fn n4_escribir_en_el_campo_lo_rellena() {
    let c = carpeta();
    let mut sesion = sesion_en(&c);
    let estado = &conversar(&mut sesion, &[json!({"accion":"estado"})])[0]["estado"];
    let campo = estado["accesibilidad"]["nodos"]
        .as_array()
        .expect("nodos")
        .iter()
        .find(|n| n["rol"] == "TextInput")
        .expect("el campo de la URL");
    let centro = &campo["rect"]["centro"];
    let url = "https://ejemplo.org/v";
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","x":centro["x"],"y":centro["y"]}),
            json!({"accion":"escribir","texto":url}),
        ],
    );
    assert_eq!(respuestas[1]["ok"], true, "{}", respuestas[1]);
    assert_eq!(respuestas[1]["estado"]["aplicacion"]["url"], url);
}

/// Caso 5: la captura queda dentro de la carpeta y una ruta que sale de
/// ella se rechaza sin escribir nada.
#[test]
fn n5_la_captura_queda_dentro_de_la_carpeta() {
    let c = carpeta();
    let mut sesion = sesion_en(&c);
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"captura","archivo":"pantalla.png"}),
            json!({"accion":"captura","archivo":"../fuera.png"}),
        ],
    );
    assert_eq!(respuestas[0]["ok"], true, "{}", respuestas[0]);
    assert!(c.path().join("pantalla.png").is_file());
    assert_eq!(codigo(&respuestas[1]), "ruta_no_permitida");
    let fuera = c.path().parent().expect("padre").join("fuera.png");
    assert!(!fuera.exists(), "se escribió {}", fuera.display());
}

/// Caso 6: la acción propia llega a la aplicación; una desconocida recibe
/// su fallo.
#[test]
fn n6_las_acciones_propias_llegan_a_la_aplicacion() {
    let c = carpeta();
    let mut sesion = sesion_en(&c);
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":ACCION_ELEGIR_FORMATO,"formato":"audio"}),
            json!({"accion":ACCION_ELEGIR_FORMATO,"formato":"otro"}),
            json!({"accion":"no_existe"}),
        ],
    );
    assert_eq!(respuestas[0]["ok"], true, "{}", respuestas[0]);
    assert_eq!(respuestas[0]["estado"]["aplicacion"]["formato"], "audio");
    assert_eq!(codigo(&respuestas[1]), "valor_fuera_de_rango");
    assert_eq!(codigo(&respuestas[2]), "accion_desconocida");
}

/// Caso 7: salir responde corto, sin el estado, y cierra el bucle.
#[test]
fn n7_salir_responde_corto_y_cierra_el_bucle() {
    let c = carpeta();
    let mut sesion = sesion_en(&c);
    let respuestas = conversar(
        &mut sesion,
        &[json!({"accion":"salir"}), json!({"accion":"estado"})],
    );
    assert_eq!(respuestas.len(), 1, "{respuestas:?}");
    assert_eq!(respuestas[0]["ok"], true);
    assert!(respuestas[0].get("estado").is_none());
    assert!(respuestas[0].to_string().len() <= TOPE_DE_LA_RESPUESTA_A_SALIR);
    assert!(sesion.terminada());
}

/// N5.3: la configuración y los datos portables van a la subcarpeta de la
/// carpeta autorizada.
#[test]
fn los_datos_portables_van_a_la_subcarpeta_autorizada() {
    let c = carpeta();
    let _sesion = sesion_en(&c);
    let sub = c.path().join(SUBCARPETA_DE_DATOS);
    assert!(sub.join(NOMBRE_ARCHIVO_CONFIGURACION).is_file());
    assert!(sub.join("celtdv-datos").is_dir());
}

/// Un texto largo sin espacios, como una ruta, y uno con espacios.
fn textos_largos() -> (String, String) {
    let ruta = format!("/{}/video.mkv", "carpeta-muy-larga".repeat(12));
    let frase = "palabra ".repeat(60);
    (ruta, frase)
}

/// L2: con una ventana de 720 puntos, ninguna línea del historial, del
/// progreso ni del resultado de la comprobación sale por la derecha.
#[test]
fn l2_los_textos_largos_no_salen_de_la_ventana_de_720() {
    let c = carpeta();
    let autorizada = super::carpeta_de(&argumentos(&c)).expect("carpeta válida");
    let subcarpeta = autorizada.raiz().join(SUBCARPETA_DE_DATOS);
    std::fs::create_dir_all(&subcarpeta).expect("subcarpeta");
    let (ruta, frase) = textos_largos();
    {
        let contexto = crate::servicio::Contexto::desde_ejecutable(
            &subcarpeta.join(super::EJECUTABLE_SIMULADO),
        )
        .expect("contexto");
        contexto
            .anotar_historial(crate::historial::EntradaHistorial {
                fecha: 0,
                titulo: frase.clone(),
                url: ruta.clone(),
                formato: crate::historial::FormatoAnotado::DescritoEnVersion1(frase.clone()),
                carpeta: std::path::PathBuf::from(&ruta),
                archivos: Vec::new(),
                resultado: crate::historial::ResultadoDescarga::Fallida {
                    mensaje: ruta.clone(),
                },
            })
            .expect("historial");
    }
    let mut app = super::aplicacion_en(&autorizada);
    app.atender(crate::ui::Mensaje::Linea(ruta.clone()));
    app.atender(crate::ui::Mensaje::ComprobacionTerminada(Ok(vec![(
        crate::plataforma::Componente::YtDlp,
        crate::instalador::ResultadoComprobacion::Actualizado {
            anterior: Some(frase.clone()),
            nueva: ruta.clone(),
        },
    )])));
    let mut sesion = Sesion::nueva(
        egui::Context::default(),
        Adaptador { app },
        super::TAMANO_DE_LA_PANTALLA,
        Some(autorizada),
    );
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","etiqueta":textos::TITULO_HISTORIAL}),
            json!({"accion":"estado"}),
        ],
    );
    assert_eq!(respuestas[0]["ok"], true, "{}", respuestas[0]);
    let nodos = respuestas[1]["estado"]["accesibilidad"]["nodos"]
        .as_array()
        .expect("nodos");
    let ancho = f64::from(super::TAMANO_DE_LA_PANTALLA.x);
    for nodo in nodos {
        if let Some(x1) = nodo["rect"]["x1"].as_f64() {
            assert!(
                x1 <= ancho,
                "control fuera de la ventana (x1 = {x1}): {nodo}"
            );
        }
    }
    let pintados = respuestas[1]["estado"]["textos"]
        .as_array()
        .expect("textos");
    let mut largos = 0;
    for texto in pintados {
        let x1 = texto["rect"]["x1"].as_f64().expect("x1");
        assert!(
            x1 <= ancho,
            "texto fuera de la ventana (x1 = {x1}): {texto}"
        );
        let contenido = texto["texto"].as_str().unwrap_or_default();
        if contenido.contains("carpeta-muy-larga") || contenido.contains("palabra palabra") {
            largos += 1;
        }
    }
    let todos: Vec<&str> = pintados
        .iter()
        .filter_map(|t| t["texto"].as_str())
        .collect();
    assert!(largos >= 3, "se pintan {largos} textos largos: {todos:?}");
}

/// A3: con la ventana en su tamaño mínimo, lo último de la pantalla (el
/// historial) se alcanza desplazando y nada sale por la derecha.
#[test]
fn en_el_tamano_minimo_todo_se_alcanza_y_nada_sale_por_la_derecha() {
    let c = carpeta();
    let autorizada = super::carpeta_de(&argumentos(&c)).expect("carpeta válida");
    let app = super::aplicacion_en(&autorizada);
    let minimo = egui::vec2(
        crate::ui::TAMANO_MINIMO_VENTANA[0],
        crate::ui::TAMANO_MINIMO_VENTANA[1],
    );
    let mut sesion = Sesion::nueva(
        egui::Context::default(),
        Adaptador { app },
        minimo,
        Some(autorizada),
    );
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","etiqueta":textos::BOTON_EXPLORAR}),
            json!({"accion":"clic","etiqueta":textos::TITULO_HISTORIAL}),
            json!({"accion":"estado"}),
        ],
    );
    assert_eq!(respuestas[0]["ok"], true, "{}", respuestas[0]);
    assert_eq!(respuestas[1]["ok"], true, "{}", respuestas[1]);
    let nodos = respuestas[2]["estado"]["accesibilidad"]["nodos"]
        .as_array()
        .expect("nodos");
    let historial = nodos
        .iter()
        .find(|n| n["etiqueta"] == textos::TITULO_HISTORIAL)
        .expect("nodo del historial");
    assert_eq!(
        historial["expandido"], true,
        "el historial se abrió: {historial}"
    );
    for nodo in nodos {
        if let Some(x1) = nodo["rect"]["x1"].as_f64() {
            assert!(
                x1 <= f64::from(minimo.x),
                "control fuera (x1 = {x1}): {nodo}"
            );
        }
    }
}

/// Z5: en la inspección, la carpeta de destino que se propone queda dentro
/// de la carpeta autorizada, no en la carpeta Descargas del usuario.
#[test]
fn la_carpeta_de_destino_propuesta_queda_dentro_de_la_autorizada() {
    let c = carpeta();
    let autorizada = super::carpeta_de(&argumentos(&c)).expect("carpeta válida");
    let app = super::aplicacion_en(&autorizada);
    let destino = std::path::Path::new(app.carpeta_destino());
    // C3: se compara sin el prefijo extendido de Windows, que la carpeta
    // autorizada trae de `canonicalize` y la propuesta no debe llevar.
    let raiz = std::path::PathBuf::from(crate::textos::ruta_legible(autorizada.raiz()));
    let esperada = raiz
        .join(SUBCARPETA_DE_DATOS)
        .join(super::SUBCARPETA_DE_DESCARGAS);
    assert_eq!(destino, esperada);
    assert!(destino.starts_with(&raiz));
    assert!(
        !app.carpeta_destino().starts_with(r"\\?\"),
        "{}",
        app.carpeta_destino()
    );
}

/// Lo que se pinta tras una consulta que devuelve estas resoluciones.
fn textos_tras_consultar(resoluciones: Vec<crate::argumentos::Resolucion>) -> Vec<String> {
    let c = carpeta();
    let autorizada = super::carpeta_de(&argumentos(&c)).expect("carpeta válida");
    let mut app = super::aplicacion_en(&autorizada);
    // La URL escrita y la consultada están vacías: la consulta es la vigente.
    app.atender(crate::ui::Mensaje::ConsultaTerminada {
        url: String::new(),
        resultado: Ok(crate::formatos::InfoConsulta::Video {
            titulo: "Pieza de sonido".into(),
            resoluciones,
        }),
    });
    let mut sesion = Sesion::nueva(
        egui::Context::default(),
        Adaptador { app },
        super::TAMANO_DE_LA_PANTALLA,
        Some(autorizada),
    );
    let respuestas = conversar(&mut sesion, &[json!({"accion":"estado"})]);
    respuestas[0]["estado"]["textos"]
        .as_array()
        .expect("textos")
        .iter()
        .filter_map(|t| t["texto"].as_str().map(str::to_string))
        .collect()
}

/// A10: un sitio que no dice las resoluciones lo avisa en español.
#[test]
fn si_el_sitio_no_da_resoluciones_se_avisa_en_espanol() {
    let sin = textos_tras_consultar(Vec::new());
    assert!(sin.iter().any(|t| t == textos::SIN_RESOLUCIONES), "{sin:?}");
    let con = textos_tras_consultar(vec![crate::argumentos::Resolucion {
        alto: 720,
        fps: Some(30),
    }]);
    assert!(
        !con.iter().any(|t| t == textos::SIN_RESOLUCIONES),
        "{con:?}"
    );
    assert!(con.iter().any(|t| t == textos::CALIDAD_MEJOR), "{con:?}");
}
