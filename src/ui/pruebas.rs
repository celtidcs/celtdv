//! Pruebas del pegamento de la interfaz con la descarga: el botón Detener
//! llega al proceso de la descarga en curso.

use super::puerto::PuertoInterfaz;
use super::*;
use crate::argumentos::{Formato, UrlVideo};
use crate::historial::ResultadoDescarga;
use crate::lista_descargas::PuertoDescarga;
use crate::plataforma::Componente;
use crate::servicio::ServicioDeLaInterfaz;
use std::path::PathBuf;

/// Aplicación sin contexto ni trabajos de arranque: no lanza ningún hilo
/// ni proceso.
/// Espera, como mucho unos segundos, a que `condicion` se cumpla: Detener
/// detiene el proceso desde un hilo de trabajo.
fn esperar(condicion: impl Fn() -> bool) -> bool {
    for _ in 0..500 {
        if condicion() {
            return true;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    condicion()
}

fn aplicacion_sin_trabajos() -> Aplicacion {
    Aplicacion::nueva(Err(Error::NadaQueDescargar), Arranque::INSPECCION)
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
        esperar(|| control.fue_cancelado()),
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
        esperar(|| nuevo.fue_cancelado()),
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
    let trabajos = vec![Trabajo {
        url,
        titulo: "v".to_string(),
        formato: Formato::Audio,
    }];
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
    aplicacion.contexto = Some(Arc::new(contexto) as Servicio);
    aplicacion.formulario.url = "https://ejemplo.org/v".to_string();
    aplicacion.formulario.carpeta_destino = temporal.path().display().to_string();
    let Some(preparada) = aplicacion.preparar_descarga() else {
        panic!("la descarga debería prepararse");
    };
    assert!(aplicacion.trabajando());
    assert_eq!(preparada.trabajos.len(), 1);
    assert!(!preparada.control.fue_cancelado());
    aplicacion.detener();
    assert!(
        esperar(|| preparada.control.fue_cancelado()),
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
    let aplicacion = Aplicacion::nueva(Ok(contexto), Arranque::INSPECCION);
    assert!(matches!(aplicacion.fase, Fase::Principal));
    let en_la_ventana = |registro: &Registro| registro.lineas().any(|l| l.contains("«sobrante»"));
    assert!(en_la_ventana(&aplicacion.registro_descarga));
    assert!(en_la_ventana(&aplicacion.registro_preparacion));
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
    Aplicacion::nueva(Ok(contexto), Arranque::INSPECCION)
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
    let resultado = textos::describir_comprobacion(
        Componente::YtDlp,
        &crate::instalador::ResultadoComprobacion::AlDia,
    );
    aplicacion.atender(Mensaje::ComprobacionTerminada(Ok(vec![(
        Componente::YtDlp,
        crate::instalador::ResultadoComprobacion::AlDia,
    )])));
    assert_eq!(
        aplicacion.registro_descarga.lineas().next_back(),
        Some(&resultado)
    );
    let linea = linea_de_yt_dlp(&aplicacion);
    assert!(!linea.contains("buscando"), "{linea}");
}

#[test]
fn si_se_cambia_la_url_despues_de_consultar_el_historial_no_guarda_el_titulo_anterior() {
    let mut aplicacion = aplicacion_sin_trabajos();
    let consultada = "https://ejemplo.org/consultado".to_string();
    aplicacion.formulario.url = consultada.clone();
    aplicacion.formulario.url_consultada = consultada.clone();
    aplicacion.formulario.consulta = EstadoConsulta::Video {
        titulo: "Vídeo consultado".into(),
        resoluciones: Vec::new(),
    };
    let titulo_de = |aplicacion: &Aplicacion| match aplicacion.formulario.trabajos() {
        Ok(trabajos) => trabajos.first().map(|t| t.titulo.clone()),
        Err(e) => panic!("debería haber un trabajo: {e}"),
    };
    assert_eq!(titulo_de(&aplicacion).as_deref(), Some("Vídeo consultado"));
    let otra = "https://ejemplo.org/otro";
    aplicacion.formulario.url = otra.to_string();
    assert_eq!(titulo_de(&aplicacion).as_deref(), Some(otra));
}

#[test]
fn la_ventana_inicial_cabe_entera_en_1024_por_768_con_barra_de_tareas() {
    assert!(cabe_centrada(
        TAMANO_VENTANA,
        PANTALLA_MINIMA,
        MARCO_DE_LA_VENTANA,
        ALTO_BARRA_DE_TAREAS
    ));
    // El tamaño de la 0.4.0 no cabía: el borde inferior tapaba la barra.
    assert!(!cabe_centrada(
        [720.0, 760.0],
        PANTALLA_MINIMA,
        MARCO_DE_LA_VENTANA,
        ALTO_BARRA_DE_TAREAS
    ));
}

#[test]
fn cabe_centrada_mira_cada_borde() {
    let pantalla = [1000.0, 800.0];
    let sin_marco = [0.0, 0.0];
    assert!(cabe_centrada([1000.0, 800.0], pantalla, sin_marco, 0.0));
    assert!(!cabe_centrada([1001.0, 100.0], pantalla, sin_marco, 0.0));
    assert!(!cabe_centrada([100.0, 801.0], pantalla, sin_marco, 0.0));
    assert!(!cabe_centrada([990.0, 100.0], pantalla, [20.0, 0.0], 0.0));
    assert!(cabe_centrada([960.0, 100.0], pantalla, [20.0, 0.0], 0.0));
    assert!(!cabe_centrada([100.0, 790.0], pantalla, [0.0, 20.0], 0.0));
    assert!(!cabe_centrada([100.0, 600.0], pantalla, sin_marco, 101.0));
    assert!(cabe_centrada([100.0, 600.0], pantalla, sin_marco, 100.0));
}

#[test]
fn el_registro_guarda_las_ultimas_lineas_hasta_su_tope() {
    let mut registro = Registro::default();
    assert!(registro.esta_vacio());
    for numero in 0..LINEAS_MAXIMAS_REGISTRO + 3 {
        registro.anotar(numero.to_string());
    }
    assert!(!registro.esta_vacio());
    assert_eq!(registro.lineas().count(), LINEAS_MAXIMAS_REGISTRO);
    assert_eq!(registro.lineas().next().map(String::as_str), Some("3"));
    let ultima = (LINEAS_MAXIMAS_REGISTRO + 2).to_string();
    assert_eq!(registro.lineas().next_back(), Some(&ultima));
    registro.vaciar();
    assert!(registro.esta_vacio());
}

#[test]
fn la_entrada_del_historial_lleva_la_fecha_del_reloj_del_contexto() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let dependencias = crate::servicio::Dependencias {
        reloj: Box::new(crate::reloj::RelojFijo(1_796_515_200)),
        ..crate::servicio::Dependencias::reales()
    };
    let Ok(contexto) =
        Contexto::desde_ejecutable_con(&temporal.path().join("celtdv"), dependencias)
    else {
        panic!("contexto portable");
    };
    let Ok(url) = UrlVideo::nueva("https://ejemplo.org/v") else {
        panic!("URL válida");
    };
    let carpeta = CarpetaDestino::sin_comprobar(temporal.path().to_path_buf());
    let (emisor, _receptor) = channel();
    let mut puerto = PuertoInterfaz {
        contexto: &contexto,
        carpeta: &carpeta,
        emisor: &emisor,
    };
    let trabajo = Trabajo {
        url,
        titulo: "v".into(),
        formato: Formato::Audio,
    };
    puerto.anotar(&trabajo, Vec::new(), ResultadoDescarga::Completada);
    let historial = contexto.historial();
    assert_eq!(historial.last().map(|e| e.fecha), Some(1_796_515_200));
}

/// Servicio simulado: sin disco, red ni procesos. Cada descarga acaba
/// bien con un archivo y el historial vive en memoria.
struct ServicioSimulado {
    configuracion: crate::config::Configuracion,
    historial: std::sync::Mutex<Vec<EntradaHistorial>>,
    registro: crate::registro::ArchivoDeRegistro,
}

impl ServicioDeLaInterfaz for ServicioSimulado {
    fn versiones(&self) -> Vec<VersionInstalada> {
        Vec::new()
    }
    fn historial(&self) -> Vec<EntradaHistorial> {
        crate::sincronizacion::bloquear(&self.historial).clone()
    }
    fn aviso_historial(&self) -> Option<&Error> {
        None
    }
    fn avisos_de_configuracion(&self) -> &[crate::config::AvisoDeConfiguracion] {
        &[]
    }
    fn registro_de_errores(&self) -> &crate::registro::ArchivoDeRegistro {
        &self.registro
    }
    fn configuracion(&self) -> &crate::config::Configuracion {
        &self.configuracion
    }
    fn faltan_componentes(&self) -> bool {
        false
    }
    fn carpeta_destino_inicial(&self) -> PathBuf {
        std::env::temp_dir()
    }
    fn ahora(&self) -> u64 {
        1_796_515_200
    }
    fn comprobar_actualizaciones(
        &self,
        _modo: crate::instalador::ModoDeComprobacion,
        _aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> crate::errores::Resultado<
        Vec<(
            crate::plataforma::Componente,
            crate::instalador::ResultadoComprobacion,
        )>,
    > {
        Ok(Vec::new())
    }
    fn consultar(
        &self,
        _url: &UrlVideo,
        _control: &ControlProceso,
    ) -> crate::errores::Resultado<InfoConsulta> {
        Err(Error::NadaQueDescargar)
    }
    fn descargar(
        &self,
        _peticion: &crate::argumentos::PeticionDescarga,
        receptor: crate::proceso::ReceptorLineas,
        _control: &ControlProceso,
    ) -> crate::errores::Resultado<crate::descargado::Descargado> {
        receptor(crate::proceso::LineaSalida::Normal(
            "[download] 100%".into(),
        ));
        Ok(crate::descargado::Descargado {
            archivos: vec![PathBuf::from("v [720p].mkv")],
            ya_existia: false,
        })
    }
    fn anotar_historial(&self, entrada: EntradaHistorial) -> crate::errores::Resultado<()> {
        crate::sincronizacion::bloquear(&self.historial).push(entrada);
        Ok(())
    }
    fn borrar_historial(&self) -> crate::errores::Resultado<()> {
        crate::sincronizacion::bloquear(&self.historial).clear();
        Ok(())
    }
    fn abrir_carpeta(&self, _carpeta: &std::path::Path) -> crate::errores::Resultado<()> {
        Ok(())
    }
}

#[test]
fn con_un_servicio_simulado_la_descarga_termina_completada_sin_disco() {
    let Ok(configuracion) = crate::config::por_defecto() else {
        panic!("configuración por defecto");
    };
    let servicio: Servicio = Arc::new(ServicioSimulado {
        configuracion,
        historial: std::sync::Mutex::new(Vec::new()),
        registro: crate::registro::ArchivoDeRegistro::nuevo(
            std::path::Path::new("registro-simulado"),
            1,
        ),
    });
    let mut aplicacion = Aplicacion::con_servicio(Ok(Arc::clone(&servicio)), Arranque::INSPECCION);
    aplicacion.formulario.url = "https://ejemplo.org/v".into();
    aplicacion.iniciar_descarga();
    for _ in 0..500 {
        aplicacion.procesar_mensajes();
        if !aplicacion.descargando() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(*aplicacion.estado_descarga(), EstadoDescarga::Completado);
    let historial = servicio.historial();
    assert_eq!(historial.len(), 1);
    assert_eq!(historial[0].fecha, 1_796_515_200);
    assert_eq!(historial[0].resultado, ResultadoDescarga::Completada);
    assert_eq!(historial[0].archivos, vec![PathBuf::from("v [720p].mkv")]);
    assert_eq!(aplicacion.historial.len(), 1, "la ventana lo ve");
}

/// Y9: el botón Cancelar consulta, pulsado en la interfaz real (por su
/// etiqueta, con el arnés de inspección), detiene el control de la consulta.
#[test]
fn pulsar_cancelar_consulta_detiene_la_consulta() {
    let mut aplicacion = aplicacion_sin_trabajos();
    let control = ControlProceso::nuevo();
    aplicacion.control_consulta = Some(Arc::clone(&control));
    aplicacion.formulario.url = "https://ejemplo.org/v".into();
    aplicacion.formulario.url_consultada = "https://ejemplo.org/v".into();
    aplicacion.formulario.consulta = EstadoConsulta::Consultando;
    aplicacion.fase = Fase::Principal;
    let mut sesion = inspeccion_egui::Sesion::nueva(
        egui::Context::default(),
        crate::inspeccion::Adaptador::nuevo(aplicacion),
        crate::inspeccion::TAMANO_DE_LA_PANTALLA,
        None,
    );
    // Un primer fotograma para que el botón exista y se pueda buscar.
    let estado = sesion.atender(&serde_json::json!({"accion": "estado"}).to_string());
    assert!(estado.get("error").is_none(), "{estado}");
    let clic = serde_json::json!({"accion": "clic", "etiqueta": textos::BOTON_CANCELAR_CONSULTA});
    let respuesta = sesion.atender(&clic.to_string());
    assert_eq!(respuesta["ok"], true, "{respuesta}");
    assert!(
        esperar(|| control.fue_cancelado()),
        "el botón llega al control de la consulta"
    );
}

/// Y9: mientras se consulta, el botón Cancelar consulta detiene la consulta
/// y la ventana dice que se canceló.
#[test]
fn cancelar_una_consulta_detiene_su_control_y_lo_dice() {
    let mut aplicacion = aplicacion_sin_trabajos();
    let control = ControlProceso::nuevo();
    aplicacion.control_consulta = Some(Arc::clone(&control));
    aplicacion.formulario.url = "https://ejemplo.org/v".into();
    aplicacion.formulario.url_consultada = "https://ejemplo.org/v".into();
    aplicacion.formulario.consulta = EstadoConsulta::Consultando;
    aplicacion.cancelar_consulta();
    assert!(esperar(|| control.fue_cancelado()));
    aplicacion.atender(Mensaje::ConsultaTerminada {
        url: "https://ejemplo.org/v".into(),
        resultado: Err(Error::Cancelada),
    });
    assert_eq!(
        aplicacion.formulario.consulta,
        EstadoConsulta::Fallida(textos::CONSULTA_CANCELADA.into())
    );
    assert!(aplicacion.control_consulta.is_none());
}

/// C3: el historial guarda las rutas sin el prefijo extendido de Windows
/// (`\\?\`), aunque la carpeta o yt-dlp lo traigan.
#[test]
fn el_historial_guarda_las_rutas_sin_el_prefijo_extendido() {
    let Ok(configuracion) = crate::config::por_defecto() else {
        panic!("configuración por defecto");
    };
    let servicio = ServicioSimulado {
        configuracion,
        historial: std::sync::Mutex::new(Vec::new()),
        registro: crate::registro::ArchivoDeRegistro::nuevo(
            std::path::Path::new("registro-simulado"),
            1,
        ),
    };
    // La letra de unidad se compone aquí para que la prueba de privacidad
    // no confunda el ejemplo con una ruta de un equipo.
    let unidad = ["C", r":\"].concat();
    let normal = format!("{unidad}Descargas");
    let carpeta = CarpetaDestino::sin_comprobar(PathBuf::from(format!(r"\\?\{normal}")));
    let (emisor, _receptor) = channel();
    let mut puerto = super::puerto::PuertoInterfaz {
        contexto: &servicio,
        carpeta: &carpeta,
        emisor: &emisor,
    };
    let Ok(url) = UrlVideo::nueva("https://ejemplo.org/v") else {
        panic!("URL válida");
    };
    let trabajo = super::puerto::Trabajo {
        url,
        titulo: "v".into(),
        formato: Formato::Audio,
    };
    puerto.anotar(
        &trabajo,
        vec![PathBuf::from(format!(r"\\?\{normal}\v.mp3"))],
        ResultadoDescarga::Completada,
    );
    let historial = servicio.historial();
    assert_eq!(historial[0].carpeta, PathBuf::from(&normal));
    assert_eq!(
        historial[0].archivos,
        vec![PathBuf::from(format!(r"{normal}\v.mp3"))]
    );
}

/// C8: al empezar una consulta nueva, el resultado de la descarga anterior
/// deja de mostrarse junto a Descargar, tanto si la dirección vale como si
/// no.
#[test]
fn una_consulta_nueva_borra_el_resultado_de_la_descarga_anterior() {
    let Ok(configuracion) = crate::config::por_defecto() else {
        panic!("configuración por defecto");
    };
    let servicio: Servicio = Arc::new(ServicioSimulado {
        configuracion,
        historial: std::sync::Mutex::new(Vec::new()),
        registro: crate::registro::ArchivoDeRegistro::nuevo(
            std::path::Path::new("registro-simulado"),
            1,
        ),
    });
    let mut aplicacion = Aplicacion::con_servicio(Ok(servicio), Arranque::INSPECCION);
    for url in ["https://ejemplo.org/otro", "no es una dirección"] {
        assert!(aplicacion.descarga.rechazar(Error::NadaQueDescargar));
        assert_ne!(*aplicacion.estado_descarga(), EstadoDescarga::Inactivo);
        aplicacion.formulario.url = url.into();
        aplicacion.lanzar_consulta();
        assert_eq!(
            *aplicacion.estado_descarga(),
            EstadoDescarga::Inactivo,
            "con {url}"
        );
    }
}

/// C10: al empezar una consulta nueva, el Progreso de la descarga anterior
/// se vacía; el de una descarga en curso y los avisos de antes de la
/// primera descarga se quedan.
#[test]
fn una_consulta_nueva_vacia_el_progreso_de_la_descarga_anterior() {
    let Ok(configuracion) = crate::config::por_defecto() else {
        panic!("configuración por defecto");
    };
    let servicio: Servicio = Arc::new(ServicioSimulado {
        configuracion,
        historial: std::sync::Mutex::new(Vec::new()),
        registro: crate::registro::ArchivoDeRegistro::nuevo(
            std::path::Path::new("registro-simulado"),
            1,
        ),
    });
    let mut aplicacion = Aplicacion::con_servicio(Ok(servicio), Arranque::INSPECCION);
    aplicacion.formulario.url = "https://ejemplo.org/otro".into();
    aplicacion.registro_descarga.vaciar();
    aplicacion
        .registro_descarga
        .anotar("aviso de arranque".into());
    aplicacion.lanzar_consulta();
    assert!(
        !aplicacion.registro_descarga.esta_vacio(),
        "sin descarga anterior no se borra nada"
    );
    assert!(aplicacion.descarga.rechazar(Error::NadaQueDescargar));
    aplicacion
        .registro_descarga
        .anotar("Error: de otra dirección".into());
    aplicacion.lanzar_consulta();
    assert!(aplicacion.registro_descarga.esta_vacio(), "se vacía");
    let Ok(_control) = aplicacion.descarga.iniciar(1, ControlProceso::nuevo()) else {
        panic!("la descarga debería iniciarse");
    };
    aplicacion.registro_descarga.anotar("[download] 50%".into());
    aplicacion.lanzar_consulta();
    assert!(
        !aplicacion.registro_descarga.esta_vacio(),
        "una descarga en curso no se toca"
    );
}

/// C11: el resultado de la última comprobación dice la misma versión de
/// ffmpeg que la línea de arriba (la de `ffmpeg -version`), no la del
/// paquete.
#[test]
fn la_comprobacion_dice_la_version_completa_de_ffmpeg() {
    let mut aplicacion = aplicacion_sin_trabajos();
    aplicacion
        .componentes
        .poner_versiones(vec![crate::servicio::VersionInstalada {
            componente: Componente::Ffmpeg,
            version: Some("n8.1.4".into()),
            ultima_comprobacion: None,
        }]);
    aplicacion.terminar_comprobacion(Ok(vec![(
        Componente::Ffmpeg,
        crate::instalador::ResultadoComprobacion::Actualizado {
            anterior: None,
            nueva: "n8.1".into(),
        },
    )]));
    assert_eq!(
        aplicacion.componentes.resultado,
        vec!["ffmpeg: instalada la versión n8.1.4.".to_string()]
    );
}

/// C12: la comprobación empezada como la empieza el botón Buscar
/// actualizaciones recuerda la versión que se mostraba, y el resultado
/// «actualizado de … a …» usa esa versión y la nueva que se muestra.
#[test]
fn buscar_actualizaciones_recuerda_la_version_que_se_mostraba() {
    let Ok(configuracion) = crate::config::por_defecto() else {
        panic!("configuración por defecto");
    };
    let servicio: Servicio = Arc::new(ServicioSimulado {
        configuracion,
        historial: std::sync::Mutex::new(Vec::new()),
        registro: crate::registro::ArchivoDeRegistro::nuevo(
            std::path::Path::new("registro-simulado"),
            1,
        ),
    });
    let mut aplicacion = Aplicacion::con_servicio(Ok(servicio), Arranque::INSPECCION);
    let version = |etiqueta: &str| crate::servicio::VersionInstalada {
        componente: Componente::Ffmpeg,
        version: Some(etiqueta.into()),
        ultima_comprobacion: None,
    };
    aplicacion
        .componentes
        .poner_versiones(vec![version("n8.1.3")]);
    aplicacion.lanzar_comprobacion(crate::instalador::ModoDeComprobacion::Forzada);
    aplicacion
        .componentes
        .poner_versiones(vec![version("n8.1.4")]);
    aplicacion.terminar_comprobacion(Ok(vec![(
        Componente::Ffmpeg,
        crate::instalador::ResultadoComprobacion::Actualizado {
            anterior: Some("n8.0".into()),
            nueva: "n8.1".into(),
        },
    )]));
    assert_eq!(
        aplicacion.componentes.resultado,
        vec!["ffmpeg: actualizado de n8.1.3 a n8.1.4.".to_string()]
    );
}
