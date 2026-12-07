//! Pruebas del pegamento de la interfaz con la descarga: el botón Detener
//! llega al proceso de la descarga en curso.

use super::*;

/// Aplicación sin contexto ni trabajos de arranque: no lanza ningún hilo
/// ni proceso.
fn aplicacion_sin_trabajos() -> Aplicacion {
    Aplicacion::nueva(
        Err(Error::NadaQueDescargar),
        Arranque {
            comprobar_al_arrancar: false,
            dialogos_nativos: false,
            aviso_de_version: false,
        },
    )
}

#[test]
fn detener_en_la_interfaz_detiene_el_proceso_de_la_descarga() {
    let mut aplicacion = aplicacion_sin_trabajos();
    let Ok(control) = aplicacion.descarga.iniciar(1, ControlProceso::nuevo()) else {
        panic!("la descarga debería iniciarse");
    };
    assert!(!control.fue_cancelado());
    aplicacion.detener();
    assert!(
        control.fue_cancelado(),
        "Detener llega al control del proceso"
    );
    assert!(matches!(
        aplicacion.estado_descarga(),
        EstadoDescarga::Deteniendo { .. }
    ));
}

#[test]
fn el_final_de_la_descarga_deja_la_interfaz_lista_para_otra() {
    let mut aplicacion = aplicacion_sin_trabajos();
    assert!(aplicacion
        .descarga
        .iniciar(1, ControlProceso::nuevo())
        .is_ok());
    aplicacion.detener();
    aplicacion.atender(Mensaje::DescargaTerminada(FinDescarga::Cancelada));
    assert_eq!(aplicacion.estado_descarga(), &EstadoDescarga::Cancelada);
    assert!(!aplicacion.trabajando());
    let Ok(nuevo) = aplicacion.descarga.iniciar(1, ControlProceso::nuevo()) else {
        panic!("tras cancelar se puede descargar otra vez");
    };
    aplicacion.detener();
    assert!(
        nuevo.fue_cancelado(),
        "Detener llega al control de la nueva"
    );
}

#[test]
fn la_lista_de_la_interfaz_se_para_con_el_control_de_la_descarga() {
    // Contexto portable en una carpeta temporal, sin herramientas
    // instaladas: si la lista no mirara el control y llegara a lanzar
    // yt-dlp, la descarga fallaría en vez de quedar cancelada.
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let Ok(contexto) = Contexto::desde_ejecutable(&temporal.path().join("celtdv")) else {
        panic!("contexto portable");
    };
    let Ok(url) = UrlVideo::nueva("https://ejemplo.org/v") else {
        panic!("URL válida");
    };
    let trabajos = vec![(url, "v".to_string(), Formato::Audio)];
    let carpeta = CarpetaDestino::sin_comprobar(temporal.path().to_path_buf());
    let control = ControlProceso::nuevo();
    assert!(control.detener().is_ok());
    let (emisor, receptor) = channel();
    let fin = descargar_en_orden(&contexto, &trabajos, &carpeta, &control, &emisor);
    assert_eq!(fin, FinDescarga::Cancelada);
    assert_eq!(receptor.try_iter().count(), 0, "no empieza ningún vídeo");
}

#[test]
fn el_hilo_de_la_descarga_recibe_el_control_que_usa_detener() {
    // Prepara una descarga real desde la interfaz, sin lanzar el hilo: el
    // control que recibiría el hilo tiene que ser el mismo al que llega el
    // botón Detener.
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let Ok(contexto) = Contexto::desde_ejecutable(&temporal.path().join("celtdv")) else {
        panic!("contexto portable");
    };
    let mut aplicacion = aplicacion_sin_trabajos();
    aplicacion.contexto = Some(Arc::new(contexto));
    aplicacion.url = "https://ejemplo.org/v".to_string();
    aplicacion.carpeta_destino = temporal.path().display().to_string();
    let Some(preparada) = aplicacion.preparar_descarga() else {
        panic!("la descarga debería prepararse");
    };
    assert!(aplicacion.trabajando());
    assert_eq!(preparada.trabajos.len(), 1);
    assert!(!preparada.control.fue_cancelado());
    aplicacion.detener();
    assert!(
        preparada.control.fue_cancelado(),
        "Detener llega al control que recibe el hilo de la descarga"
    );
}
