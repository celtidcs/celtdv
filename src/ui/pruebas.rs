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

#[test]
fn con_una_configuracion_con_errores_arranca_y_lo_dice_en_la_ventana_y_el_registro() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ejecutable = temporal.path().join("celtdv");
    let Ok(ruta) = crate::rutas::archivo_configuracion(&ejecutable) else {
        panic!("ruta de la configuración");
    };
    let contenido = format!(
        "{}\n[sobrante]\nx = 1\n",
        crate::config::TEXTO_CONFIGURACION_POR_DEFECTO
    );
    assert!(std::fs::write(&ruta, &contenido).is_ok());
    let Ok(contexto) = Contexto::desde_ejecutable(&ejecutable) else {
        panic!("una clave desconocida no impide arrancar");
    };
    let registro = crate::registro::ruta_archivo(contexto.carpetas().registro());
    let aplicacion = Aplicacion::nueva(
        Ok(contexto),
        Arranque {
            comprobar_al_arrancar: false,
            dialogos_nativos: false,
            aviso_de_version: false,
        },
    );
    assert!(matches!(aplicacion.fase, Fase::Principal));
    let en_la_ventana = |lineas: &[String]| lineas.iter().any(|l| l.contains("«sobrante»"));
    assert!(en_la_ventana(aplicacion.registro_descarga.lineas()));
    assert!(en_la_ventana(aplicacion.registro_preparacion.lineas()));
    let anotado = std::fs::read_to_string(&registro).unwrap_or_default();
    assert!(anotado.contains("«sobrante»"), "{anotado}");
    assert_eq!(
        std::fs::read_to_string(&ruta).ok().as_deref(),
        Some(contenido.as_str())
    );
}

/// Aplicación con un contexto portable vacío, sin trabajos de arranque.
fn aplicacion_con_contexto(temporal: &tempfile::TempDir) -> Aplicacion {
    let Ok(contexto) = Contexto::desde_ejecutable(&temporal.path().join("celtdv")) else {
        panic!("contexto portable");
    };
    Aplicacion::nueva(
        Ok(contexto),
        Arranque {
            comprobar_al_arrancar: false,
            dialogos_nativos: false,
            aviso_de_version: false,
        },
    )
}

fn linea_de_yt_dlp(aplicacion: &Aplicacion) -> String {
    aplicacion
        .lineas_de_componentes()
        .into_iter()
        .find(|l| l.starts_with("yt-dlp"))
        .unwrap_or_default()
}

#[test]
fn mientras_se_instala_componentes_dice_lo_que_se_hace_y_no_sin_instalar() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let mut aplicacion = aplicacion_con_contexto(&temporal);
    assert!(linea_de_yt_dlp(&aplicacion).contains(textos::SIN_INSTALAR));
    aplicacion.atender(Mensaje::Evento(EventoPreparacion::Descargando {
        componente: Componente::YtDlp,
        version: "2026.12.06".into(),
    }));
    let linea = linea_de_yt_dlp(&aplicacion);
    assert!(linea.contains("2026.12.06"), "{linea}");
    assert!(!linea.contains(textos::SIN_INSTALAR), "{linea}");
}

#[test]
fn al_terminar_la_comprobacion_el_progreso_acaba_con_el_resultado() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let mut aplicacion = aplicacion_con_contexto(&temporal);
    aplicacion.atender(Mensaje::Evento(EventoPreparacion::Comprobando(
        Componente::YtDlp,
    )));
    let resultado = "yt-dlp: está al día.".to_string();
    aplicacion.atender(Mensaje::ComprobacionTerminada {
        resumen: vec![resultado.clone()],
        fatal: None,
    });
    assert_eq!(
        aplicacion.registro_descarga.lineas().last(),
        Some(&resultado)
    );
    let linea = linea_de_yt_dlp(&aplicacion);
    assert!(!linea.contains("buscando"), "{linea}");
}

#[test]
fn si_se_cambia_la_url_despues_de_consultar_el_historial_no_guarda_el_titulo_anterior() {
    let mut aplicacion = aplicacion_sin_trabajos();
    let consultada = "https://ejemplo.org/consultado".to_string();
    aplicacion.url = consultada.clone();
    aplicacion.url_consultada = consultada.clone();
    aplicacion.consulta = EstadoConsulta::Video {
        titulo: "Vídeo consultado".into(),
        resoluciones: Vec::new(),
    };
    let titulo_de = |aplicacion: &Aplicacion| match aplicacion.trabajos_de_descarga() {
        Ok(trabajos) => trabajos.first().map(|(_, titulo, _)| titulo.clone()),
        Err(e) => panic!("debería haber un trabajo: {e}"),
    };
    assert_eq!(titulo_de(&aplicacion).as_deref(), Some("Vídeo consultado"));
    let otra = "https://ejemplo.org/otro";
    aplicacion.url = otra.to_string();
    assert_eq!(titulo_de(&aplicacion).as_deref(), Some(otra));
}
