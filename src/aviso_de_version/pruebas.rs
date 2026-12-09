//! Pruebas N10 de la integración de aviso-version-github, copiadas de la
//! referencia, más la recomendada de la cabecera User-Agent. Ninguna sale
//! a la red.

use super::{
    arrancar, PreferenciasDeVersion, Registro, NOMBRE_DEL_PROGRAMA,
    REPOSITORIO_DE_VERSIONES_POR_DEFECTO,
};
use aviso_version_github::{
    AjustesDeVersionNueva, ConsultaDeVersion, FalloDeComprobacion, OrigenDeLasVersiones,
    ProgramaQueConsulta, URL_API_DE_GITHUB,
};
use std::cell::Cell;
use std::sync::{Arc, Mutex};

/// Versión local de las pruebas.
const VERSION_LOCAL: &str = "1.2.0";

/// Consulta falsa que devuelve siempre la misma respuesta.
struct ConsultaFalsa(Result<String, FalloDeComprobacion>);

impl ConsultaDeVersion for ConsultaFalsa {
    fn pedir(&self, _url: &str) -> Result<String, FalloDeComprobacion> {
        self.0.clone()
    }
}

/// Respuesta de la API con la etiqueta dada.
fn publicada(etiqueta: &str) -> Result<String, FalloDeComprobacion> {
    Ok(format!(r#"{{"tag_name":"{etiqueta}"}}"#))
}

/// Un registro que guarda lo que recibe, para comprobarlo.
fn registro_de_prueba() -> (Registro, Arc<Mutex<Vec<String>>>) {
    let apuntes = Arc::new(Mutex::new(Vec::new()));
    let destino = Arc::clone(&apuntes);
    let registro: Registro = Arc::new(move |fallo: &dyn std::fmt::Display| {
        destino
            .lock()
            .expect("registro no envenenado")
            .push(fallo.to_string());
    });
    (registro, apuntes)
}

/// Arranca con las preferencias y la respuesta dadas y devuelve si se fabricó la consulta,
/// lo que llegó por el canal (None si no hubo canal) y lo registrado.
fn arrancar_con(
    preferencias: &PreferenciasDeVersion,
    respuesta: Result<String, FalloDeComprobacion>,
) -> (bool, Option<Option<String>>, Vec<String>) {
    let fabricada = Cell::new(false);
    let (registro, apuntes) = registro_de_prueba();
    let canal = arrancar(
        preferencias,
        VERSION_LOCAL,
        |_origen: &OrigenDeLasVersiones| -> Box<dyn ConsultaDeVersion> {
            fabricada.set(true);
            Box::new(ConsultaFalsa(respuesta))
        },
        registro,
    );
    let llegado = canal.map(|recibir| {
        recibir
            .recv()
            .expect("el hilo tiene que enviar un resultado")
            .map(|aviso| aviso.version)
    });
    let registrado = apuntes.lock().expect("registro no envenenado").clone();
    (fabricada.get(), llegado, registrado)
}

/// 1. Con la opción desactivada no se fabrica ninguna consulta.
#[test]
fn desactivada_no_fabrica_la_consulta() {
    let preferencias = PreferenciasDeVersion {
        comprobar_version_nueva: false,
        ..PreferenciasDeVersion::default()
    };
    assert_eq!(
        arrancar_con(&preferencias, publicada("v9.0.0")),
        (false, None, Vec::new())
    );
}

/// 2. Con ajustes no válidos no se fabrica la consulta y el fallo se registra.
#[test]
fn ajustes_no_validos_se_registran_sin_fabricar() {
    let preferencias = PreferenciasDeVersion {
        ajustes_de_version: AjustesDeVersionNueva::para_repositorio(""),
        ..PreferenciasDeVersion::default()
    };
    let (fabricada, llegado, registrado) = arrancar_con(&preferencias, publicada("v9.0.0"));
    assert!(!fabricada && llegado.is_none());
    assert_eq!(
        registrado.len(),
        1,
        "el fallo tiene que registrarse: {registrado:?}"
    );
}

/// 3. Una versión publicada mayor llega como aviso.
#[test]
fn version_mayor_llega_como_aviso() {
    let (fabricada, llegado, registrado) =
        arrancar_con(&PreferenciasDeVersion::default(), publicada("v1.3.0"));
    assert!(fabricada && registrado.is_empty());
    assert_eq!(llegado, Some(Some("1.3.0".to_string())));
}

/// 4. La misma versión no produce aviso ni fallo.
#[test]
fn misma_version_no_avisa() {
    let (_, llegado, registrado) =
        arrancar_con(&PreferenciasDeVersion::default(), publicada("v1.2.0"));
    assert_eq!(llegado, Some(None));
    assert!(registrado.is_empty());
}

/// 5. Un fallo de red no avisa, se registra y no provoca un pánico.
#[test]
fn fallo_de_red_se_registra_sin_avisar() {
    let (_, llegado, registrado) = arrancar_con(
        &PreferenciasDeVersion::default(),
        Err(FalloDeComprobacion::Red("sin conexión".into())),
    );
    assert_eq!(llegado, Some(None));
    assert_eq!(
        registrado.len(),
        1,
        "el fallo tiene que registrarse: {registrado:?}"
    );
}

/// Las constantes del programa son válidas para la biblioteca, y las preferencias leídas
/// sin estos campos quedan activadas con los ajustes de fábrica.
#[test]
fn las_constantes_y_los_valores_de_fabrica_son_validos() {
    assert!(ProgramaQueConsulta::nuevo(NOMBRE_DEL_PROGRAMA, "1.0.0").is_ok());
    assert!(
        OrigenDeLasVersiones::desde_ajustes(&AjustesDeVersionNueva::para_repositorio(
            REPOSITORIO_DE_VERSIONES_POR_DEFECTO
        ))
        .is_ok()
    );
    let leidas: PreferenciasDeVersion = serde_json::from_str("{}").expect("JSON válido");
    assert_eq!(leidas, PreferenciasDeVersion::default());
}

/// Recomendada desde la 0.3.0: la consulta real se presenta con el nombre
/// del programa (vigila que no caiga en `ConsultaHttps::nueva`). No sale a
/// la red: preparar la consulta solo lee el proxy del sistema.
#[test]
fn la_consulta_real_se_presenta_con_el_nombre_del_programa() {
    use aviso_version_github::cabecera_de_usuario_para;
    let origen = OrigenDeLasVersiones::desde_ajustes(&AjustesDeVersionNueva::para_repositorio(
        REPOSITORIO_DE_VERSIONES_POR_DEFECTO,
    ))
    .expect("origen válido");
    let programa = ProgramaQueConsulta::nuevo(NOMBRE_DEL_PROGRAMA, env!("CARGO_PKG_VERSION"))
        .expect("programa válido");
    assert_eq!(
        super::consulta_real(&origen).cabecera_de_usuario(),
        Some(cabecera_de_usuario_para(Some(&programa)))
    );
}

/// La sección `[aviso_de_version]` de la configuración por defecto trae los
/// valores de fábrica.
#[test]
fn la_configuracion_por_defecto_trae_la_seccion_de_fabrica() {
    let configuracion = crate::config::por_defecto().expect("configuración por defecto");
    assert_eq!(
        configuracion.aviso_de_version,
        PreferenciasDeVersion::default()
    );
}

/// Texto con que la biblioteca entrega un estado HTTP de error: el de ureq.
fn fallo_de_estado(estado: u16) -> FalloDeComprobacion {
    FalloDeComprobacion::Red(aviso_version_github::ureq::Error::StatusCode(estado).to_string())
}

/// Consulta falsa que responde según la dirección: la última publicación
/// (`…/releases/latest`) o la lista de publicaciones. Guarda las
/// direcciones pedidas.
struct ConsultaPorDireccion {
    ultima: Result<String, FalloDeComprobacion>,
    lista: Result<String, FalloDeComprobacion>,
    pedidas: Arc<Mutex<Vec<String>>>,
}

impl ConsultaDeVersion for ConsultaPorDireccion {
    fn pedir(&self, url: &str) -> Result<String, FalloDeComprobacion> {
        if let Ok(mut pedidas) = self.pedidas.lock() {
            pedidas.push(url.to_string());
        }
        if url.ends_with("/latest") {
            self.ultima.clone()
        } else {
            self.lista.clone()
        }
    }
}

/// Arranca con las respuestas dadas para la última publicación y para la
/// lista, y devuelve lo que llegó, lo registrado y las direcciones pedidas.
fn arrancar_con_lista(
    ultima: Result<String, FalloDeComprobacion>,
    lista: Result<String, FalloDeComprobacion>,
) -> (Option<Option<String>>, Vec<String>, Vec<String>) {
    let (registro, apuntes) = registro_de_prueba();
    let pedidas = Arc::new(Mutex::new(Vec::new()));
    let para_la_consulta = Arc::clone(&pedidas);
    let canal = arrancar(
        &PreferenciasDeVersion::default(),
        VERSION_LOCAL,
        move |_origen: &OrigenDeLasVersiones| -> Box<dyn ConsultaDeVersion> {
            Box::new(ConsultaPorDireccion {
                ultima,
                lista,
                pedidas: para_la_consulta,
            })
        },
        registro,
    );
    let llegado = canal.map(|recibir| {
        recibir
            .recv()
            .expect("el hilo tiene que enviar un resultado")
            .map(|aviso| aviso.version)
    });
    let registrado = apuntes.lock().expect("registro no envenenado").clone();
    let pedidas = pedidas.lock().expect("lista no envenenada").clone();
    (llegado, registrado, pedidas)
}

/// Un repositorio público sin ninguna publicación: GitHub responde 404 a
/// releases/latest y una lista vacía a releases (medido el 2026-12-07 con
/// octocat/Hello-World). No es un fallo: ni aviso ni registro.
#[test]
fn sin_publicaciones_no_es_un_fallo() {
    let (llegado, registrado, pedidas) =
        arrancar_con_lista(Err(fallo_de_estado(404)), Ok("[]".to_string()));
    assert_eq!(llegado, Some(None));
    assert!(registrado.is_empty(), "no es un fallo: {registrado:?}");
    assert_eq!(
        pedidas,
        vec![
            format!("{URL_API_DE_GITHUB}/repos/{REPOSITORIO_DE_VERSIONES_POR_DEFECTO}/releases/latest"),
            format!("{URL_API_DE_GITHUB}/repos/{REPOSITORIO_DE_VERSIONES_POR_DEFECTO}/releases?per_page=1"),
        ]
    );
}

/// Con solo publicaciones previas o borradores tampoco hay una estable que
/// comparar: no es un fallo.
#[test]
fn solo_publicaciones_previas_no_es_un_fallo() {
    let previas = r#"[{"tag_name":"v9.0.0-rc.1","prerelease":true,"draft":false}]"#;
    let (llegado, registrado, _) =
        arrancar_con_lista(Err(fallo_de_estado(404)), Ok(previas.to_string()));
    assert_eq!(llegado, Some(None));
    assert!(registrado.is_empty(), "no es un fallo: {registrado:?}");
}

/// Si la lista también da 404, el repositorio no existe o no es público: se
/// registra eso, en español, y no un «fallo de red».
#[test]
fn repositorio_que_no_existe_se_registra_como_tal() {
    let (llegado, registrado, pedidas) =
        arrancar_con_lista(Err(fallo_de_estado(404)), Err(fallo_de_estado(404)));
    assert_eq!(llegado, Some(None));
    assert_eq!(registrado.len(), 1, "{registrado:?}");
    assert!(
        registrado[0].contains("no existe o no es público"),
        "{registrado:?}"
    );
    assert!(registrado[0].contains(&pedidas[0]), "{registrado:?}");
    assert!(!registrado[0].contains("fallo de red"), "{registrado:?}");
}

/// Si la lista trae una publicación estable, el 404 no se explica por falta
/// de publicaciones: se registra.
#[test]
fn un_404_con_publicaciones_estables_se_registra() {
    let estable = r#"[{"tag_name":"v1.0.0","prerelease":false,"draft":false}]"#;
    let (_, registrado, _) = arrancar_con_lista(Err(fallo_de_estado(404)), Ok(estable.to_string()));
    assert_eq!(registrado.len(), 1, "{registrado:?}");
}

/// Otro estado de error se registra como siempre y no se pide la lista.
#[test]
fn otro_estado_se_registra_sin_pedir_la_lista() {
    let (llegado, registrado, pedidas) =
        arrancar_con_lista(Err(fallo_de_estado(500)), Ok("[]".to_string()));
    assert_eq!(llegado, Some(None));
    assert_eq!(registrado, vec![fallo_de_estado(500).to_string()]);
    assert_eq!(pedidas.len(), 1, "{pedidas:?}");
}
