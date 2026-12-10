//! Pruebas de `servicio` que no necesitan yt-dlp.

use super::*;

/// Lo que llega a la ventana con las líneas dadas, los destinos anotados y
/// si se marcó que el archivo ya existía.
fn lo_que_llega_y_si_ya_existia(
    lineas: Vec<LineaSalida>,
    archivo: &Path,
) -> (Vec<LineaSalida>, Vec<PathBuf>, bool) {
    let recibidas: Arc<Mutex<Vec<LineaSalida>>> = Arc::default();
    let copia = Arc::clone(&recibidas);
    let receptor: ReceptorLineas = Arc::new(move |linea| bloquear(&copia).push(linea));
    let destinos: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    let ya_existia = Arc::new(AtomicBool::new(false));
    let filtro = receptor_de_la_descarga(
        receptor,
        archivo.to_path_buf(),
        Arc::clone(&destinos),
        Arc::clone(&ya_existia),
    );
    for linea in lineas {
        filtro(linea);
    }
    let recibidas = bloquear(&recibidas).clone();
    let destinos = bloquear(&destinos).clone();
    (recibidas, destinos, ya_existia.load(Ordering::SeqCst))
}

/// Lo que llega a la ventana con las líneas dadas y los destinos anotados.
fn lo_que_llega(lineas: Vec<LineaSalida>, archivo: &Path) -> (Vec<LineaSalida>, Vec<PathBuf>) {
    let (recibidas, destinos, _) = lo_que_llega_y_si_ya_existia(lineas, archivo);
    (recibidas, destinos)
}

#[test]
fn el_aviso_de_archivo_ya_descargado_se_marca_y_llega_a_la_ventana() {
    let archivo = Path::new(NOMBRE_ARCHIVO_RUTAS_FINALES);
    let aviso = "[download] /tmp/Vídeo [360p30].mkv has already been downloaded".to_string();
    let (recibidas, _, ya_existia) =
        lo_que_llega_y_si_ya_existia(vec![LineaSalida::Normal(aviso.clone())], archivo);
    assert!(ya_existia);
    assert_eq!(recibidas, vec![LineaSalida::Normal(aviso)]);
}

#[test]
fn una_descarga_normal_no_se_marca_como_ya_descargada() {
    let archivo = Path::new(NOMBRE_ARCHIVO_RUTAS_FINALES);
    let lineas = vec![
        LineaSalida::Normal("[download] Destination: /tmp/v.mkv".into()),
        LineaSalida::Normal("[download] 100% of 7.39MiB".into()),
        LineaSalida::Aviso("WARNING: has already been downloaded".into()),
    ];
    let (_, _, ya_existia) = lo_que_llega_y_si_ya_existia(lineas, archivo);
    assert!(!ya_existia);
}

#[test]
fn el_aviso_interno_de_las_rutas_finales_no_llega_a_la_ventana() {
    let archivo = Path::new("datos")
        .join("tmp")
        .join(NOMBRE_ARCHIVO_RUTAS_FINALES);
    let interna = format!("[info] Writing '%(filepath)s' to: {}", archivo.display());
    let normal = "[download] 100% of 7.39MiB".to_string();
    let (recibidas, _) = lo_que_llega(
        vec![
            LineaSalida::Normal(interna),
            LineaSalida::Normal(normal.clone()),
        ],
        &archivo,
    );
    assert_eq!(recibidas, vec![LineaSalida::Normal(normal)]);
}

#[test]
fn los_destinos_se_siguen_anotando() {
    let archivo = Path::new(NOMBRE_ARCHIVO_RUTAS_FINALES);
    let linea = "[download] Destination: video.f397.mp4".to_string();
    let (recibidas, destinos) = lo_que_llega(vec![LineaSalida::Normal(linea)], archivo);
    assert_eq!(recibidas.len(), 1);
    assert_eq!(destinos.len(), 1, "{destinos:?}");
}

/// El panel Componentes muestra de ffmpeg la versión del nombre del archivo
/// instalado (`n8.1`), no la etiqueta `latest` con que la publica
/// FFmpeg-Builds.
#[test]
fn el_panel_componentes_muestra_la_version_visible_de_ffmpeg_n8_1_y_no_latest() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let Ok(contexto) = Contexto::desde_ejecutable(&temporal.path().join("celtdv")) else {
        panic!("contexto");
    };
    let instalado = estado::EstadoComponente {
        version: Some(estado::ETIQUETA_SIN_VERSION.to_string()),
        archivo: Some("ffmpeg-n8.1-latest-linux64-gpl-8.1.tar.xz".into()),
        ultima_comprobacion: Some(1_796_515_200),
        ..estado::EstadoComponente::default()
    };
    assert!(estado::escribir(
        contexto.carpetas().binarios(),
        Componente::Ffmpeg,
        &instalado
    )
    .is_ok());
    let versiones = contexto.versiones();
    let ffmpeg = versiones
        .iter()
        .find(|v| v.componente == Componente::Ffmpeg)
        .map(|v| v.version.clone());
    assert_eq!(ffmpeg, Some(Some("n8.1".to_string())), "{versiones:?}");
}

/// Probador simulado: responde siempre lo mismo y cuenta las preguntas.
struct ProbadorSimulado {
    respuesta: Option<String>,
    preguntas: std::cell::Cell<usize>,
}

impl ProbadorBinarios for ProbadorSimulado {
    fn probar(&self, binario: &Path, argumentos: &[&str]) -> Resultado<String> {
        self.preguntas.set(self.preguntas.get() + 1);
        assert_eq!(argumentos, ["-version"]);
        self.respuesta.clone().ok_or_else(|| Error::ProcesoFallido {
            programa: binario.to_path_buf(),
            codigo: Some(1),
            ultimo_error: None,
        })
    }
}

fn probador(respuesta: Option<&str>) -> ProbadorSimulado {
    ProbadorSimulado {
        respuesta: respuesta.map(str::to_string),
        preguntas: std::cell::Cell::new(0),
    }
}

/// Contexto con ffmpeg n8.1 de FFmpeg-Builds instalado con la huella dada.
fn con_ffmpeg_instalado(temporal: &tempfile::TempDir, sha256: &str) -> Contexto {
    let Ok(contexto) = Contexto::desde_ejecutable(&temporal.path().join("celtdv")) else {
        panic!("contexto");
    };
    instalar_ffmpeg(&contexto, sha256);
    contexto
}

fn instalar_ffmpeg(contexto: &Contexto, sha256: &str) {
    let instalado = estado::EstadoComponente {
        version: Some(estado::ETIQUETA_SIN_VERSION.to_string()),
        archivo: Some("ffmpeg-n8.1-latest-win64-gpl-8.1.zip".into()),
        sha256: Some(sha256.into()),
        ultima_comprobacion: Some(1_796_515_200),
    };
    assert!(estado::escribir(
        contexto.carpetas().binarios(),
        Componente::Ffmpeg,
        &instalado
    )
    .is_ok());
}

fn version_de(versiones: &[VersionInstalada], componente: Componente) -> Option<String> {
    versiones
        .iter()
        .find(|v| v.componente == componente)
        .and_then(|v| v.version.clone())
}

const SALIDA_FFMPEG: &str =
    "ffmpeg version n8.1.4-6-gb017be31ff-20261209 Copyright (c) 2000-2026 the FFmpeg developers\n";

#[test]
fn componentes_muestra_la_version_completa_de_ffmpeg() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let contexto = con_ffmpeg_instalado(&temporal, "aa");
    let p = probador(Some(SALIDA_FFMPEG));
    let versiones = contexto.versiones_con(&p);
    assert_eq!(
        version_de(&versiones, Componente::Ffmpeg),
        Some("n8.1.4".into())
    );
    assert_eq!(p.preguntas.get(), 1, "solo se pregunta a ffmpeg");
}

#[test]
fn la_version_completa_se_pregunta_una_vez_por_paquete() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let contexto = con_ffmpeg_instalado(&temporal, "aa");
    let p = probador(Some(SALIDA_FFMPEG));
    let _ = contexto.versiones_con(&p);
    let _ = contexto.versiones_con(&p);
    assert_eq!(p.preguntas.get(), 1, "la segunda vez sale de la memoria");
    instalar_ffmpeg(&contexto, "bb");
    let otra = probador(Some(
        "ffmpeg version n8.1.5-1-gabcdef0-20261220 Copyright\n",
    ));
    let versiones = contexto.versiones_con(&otra);
    assert_eq!(
        otra.preguntas.get(),
        1,
        "paquete nuevo: se pregunta otra vez"
    );
    assert_eq!(
        version_de(&versiones, Componente::Ffmpeg),
        Some("n8.1.5".into())
    );
}

#[test]
fn si_ffmpeg_no_responde_queda_la_version_del_paquete() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let contexto = con_ffmpeg_instalado(&temporal, "aa");
    for respuesta in [None, Some("otra cosa\n")] {
        let p = probador(respuesta);
        let versiones = contexto.versiones_con(&p);
        assert_eq!(
            version_de(&versiones, Componente::Ffmpeg),
            Some("n8.1".into())
        );
    }
}

#[test]
fn sin_ffmpeg_instalado_no_se_le_pregunta() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let Ok(contexto) = Contexto::desde_ejecutable(&temporal.path().join("celtdv")) else {
        panic!("contexto");
    };
    let p = probador(Some(SALIDA_FFMPEG));
    let versiones = contexto.versiones_con(&p);
    assert_eq!(p.preguntas.get(), 0);
    assert_eq!(version_de(&versiones, Componente::Ffmpeg), None);
}

/// Cómo acaba el yt-dlp simulado.
#[derive(Clone, Copy)]
enum FinSimulado {
    Bien,
    Detenido,
    Falla,
}

/// yt-dlp simulado: escribe unas líneas, anota unas rutas finales y acaba
/// como se le diga, sin lanzar ningún proceso.
struct EjecutorSimulado {
    lineas: Vec<String>,
    rutas_finales: Option<(PathBuf, String)>,
    fin: FinSimulado,
}

impl EjecutorYtDlp for EjecutorSimulado {
    fn ejecutar(
        &self,
        orden: &OrdenYtDlp,
        receptor: ReceptorLineas,
        _control: &ControlProceso,
    ) -> Resultado<()> {
        for linea in &self.lineas {
            receptor(LineaSalida::Normal(linea.clone()));
        }
        if let Some((archivo, texto)) = &self.rutas_finales {
            let _ = fs::write(archivo, texto);
        }
        match self.fin {
            FinSimulado::Bien => Ok(()),
            FinSimulado::Detenido => Err(Error::Cancelada),
            FinSimulado::Falla => Err(Error::ProcesoFallido {
                programa: orden.programa.clone(),
                codigo: Some(1),
                ultimo_error: Some("ERROR: simulado".into()),
            }),
        }
    }

    fn consultar(&self, _orden: &OrdenYtDlp, _control: &ControlProceso) -> Resultado<String> {
        Ok(String::new())
    }
}

/// Contexto en `temporal` con el yt-dlp simulado y un reloj fijo.
fn con_ejecutor(temporal: &tempfile::TempDir, ejecutor: EjecutorSimulado) -> Contexto {
    let dependencias = Dependencias {
        ejecutor: Box::new(ejecutor),
        reloj: Box::new(crate::reloj::RelojFijo(1_796_515_200)),
        ..Dependencias::reales()
    };
    let Ok(contexto) =
        Contexto::desde_ejecutable_con(&temporal.path().join("celtdv"), dependencias)
    else {
        panic!("contexto");
    };
    contexto
}

fn peticion(carpeta: &Path) -> PeticionDescarga {
    let Ok(url) = UrlVideo::nueva("https://ejemplo.invalid/video") else {
        panic!("URL válida");
    };
    PeticionDescarga {
        url,
        carpeta_destino: crate::carpeta_destino::CarpetaDestino::sin_comprobar(
            carpeta.to_path_buf(),
        ),
        formato: crate::argumentos::Formato::Audio,
    }
}

fn sin_lineas() -> ReceptorLineas {
    Arc::new(|_| {})
}

fn temporal() -> tempfile::TempDir {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    temporal
}

#[test]
fn al_detener_se_borran_los_parciales_anotados() {
    let temporal = temporal();
    let parcial = temporal.path().join("v.mkv.part");
    let destino = temporal.path().join("v.mkv");
    assert!(fs::write(&parcial, b"a medias").is_ok());
    let contexto = con_ejecutor(
        &temporal,
        EjecutorSimulado {
            lineas: vec![format!("[download] Destination: {}", destino.display())],
            rutas_finales: None,
            fin: FinSimulado::Detenido,
        },
    );
    let resultado = contexto.descargar(
        &peticion(temporal.path()),
        sin_lineas(),
        &ControlProceso::nuevo(),
    );
    assert!(matches!(resultado, Err(Error::Cancelada)));
    assert!(!parcial.exists(), "el parcial se borra");
    let registro = crate::registro::ruta_archivo(contexto.carpetas().registro());
    assert!(
        !fs::read_to_string(registro)
            .unwrap_or_default()
            .contains("[descarga]"),
        "detener no es un error que anotar"
    );
}

#[test]
fn una_descarga_que_falla_queda_en_el_registro() {
    let temporal = temporal();
    let contexto = con_ejecutor(
        &temporal,
        EjecutorSimulado {
            lineas: Vec::new(),
            rutas_finales: None,
            fin: FinSimulado::Falla,
        },
    );
    let resultado = contexto.descargar(
        &peticion(temporal.path()),
        sin_lineas(),
        &ControlProceso::nuevo(),
    );
    assert!(matches!(resultado, Err(Error::ProcesoFallido { .. })));
    let registro = crate::registro::ruta_archivo(contexto.carpetas().registro());
    let anotado = fs::read_to_string(registro).unwrap_or_default();
    assert!(anotado.contains("[descarga]"), "{anotado}");
    assert!(anotado.contains("ERROR: simulado"), "{anotado}");
}

#[test]
fn las_rutas_finales_se_leen_sin_lineas_en_blanco_y_el_archivo_se_borra() {
    let temporal = temporal();
    let rutas = temporal
        .path()
        .join("celtdv-datos")
        .join("tmp")
        .join(NOMBRE_ARCHIVO_RUTAS_FINALES);
    let contexto = con_ejecutor(
        &temporal,
        EjecutorSimulado {
            lineas: Vec::new(),
            rutas_finales: Some((rutas.clone(), "\n  uno.mkv  \n\n dos.mp3\n\n".into())),
            fin: FinSimulado::Bien,
        },
    );
    assert_eq!(
        contexto.rutas_herramientas().archivo_rutas_finales,
        rutas,
        "el simulado escribe donde yt-dlp"
    );
    let Ok(descargado) = contexto.descargar(
        &peticion(temporal.path()),
        sin_lineas(),
        &ControlProceso::nuevo(),
    ) else {
        panic!("descarga simulada");
    };
    assert_eq!(
        descargado.archivos,
        vec![PathBuf::from("uno.mkv"), PathBuf::from("dos.mp3")]
    );
    assert!(!descargado.ya_existia);
    assert!(!rutas.exists());
    assert!(leer_rutas_finales(&rutas).is_empty(), "sin archivo, nada");
}

#[test]
fn el_contexto_da_la_hora_de_su_reloj() {
    let temporal = temporal();
    let contexto = con_ejecutor(
        &temporal,
        EjecutorSimulado {
            lineas: Vec::new(),
            rutas_finales: None,
            fin: FinSimulado::Bien,
        },
    );
    assert_eq!(contexto.ahora(), 1_796_515_200);
}

/// Y8: una consulta no espera a que termine la descarga en curso.
#[test]
fn una_consulta_no_espera_a_la_descarga_en_curso() {
    let temporal = temporal();
    let contexto = con_ejecutor(
        &temporal,
        EjecutorSimulado {
            lineas: Vec::new(),
            rutas_finales: None,
            fin: FinSimulado::Bien,
        },
    );
    let Ok(url) = UrlVideo::nueva("https://ejemplo.invalid/video") else {
        panic!("URL válida");
    };
    let (emisor, receptor) = std::sync::mpsc::channel();
    std::thread::scope(|hilos| {
        // Lo que retiene una descarga mientras dura.
        let _descarga = contexto.tomar_cerrojo();
        hilos.spawn(|| {
            let _ = contexto.consultar(&url, &ControlProceso::nuevo());
            let _ = emisor.send(());
        });
        assert!(
            receptor
                .recv_timeout(std::time::Duration::from_secs(5))
                .is_ok(),
            "la consulta se quedó esperando a la descarga"
        );
    });
}

/// yt-dlp simulado cuya consulta no acaba hasta que la detienen.
struct ConsultaColgada;

impl EjecutorYtDlp for ConsultaColgada {
    fn ejecutar(
        &self,
        _orden: &OrdenYtDlp,
        _receptor: ReceptorLineas,
        _control: &ControlProceso,
    ) -> Resultado<()> {
        Ok(())
    }

    fn consultar(&self, _orden: &OrdenYtDlp, control: &ControlProceso) -> Resultado<String> {
        let inicio = std::time::Instant::now();
        while !control.fue_cancelado() {
            assert!(
                inicio.elapsed() < std::time::Duration::from_secs(30),
                "nadie detuvo la consulta"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Err(Error::Cancelada)
    }
}

/// Y9: una consulta que no responde se detiene al vencer su tiempo máximo
/// y lo dice.
#[test]
fn una_consulta_que_no_responde_se_detiene_al_vencer_su_tiempo() {
    let temporal = temporal();
    let dependencias = Dependencias {
        ejecutor: Box::new(ConsultaColgada),
        ..Dependencias::reales()
    };
    let Ok(mut contexto) =
        Contexto::desde_ejecutable_con(&temporal.path().join("celtdv"), dependencias)
    else {
        panic!("contexto");
    };
    contexto.configuracion.general.segundos_maximos_de_consulta = std::num::NonZeroU64::MIN;
    let Ok(url) = UrlVideo::nueva("https://ejemplo.invalid/video") else {
        panic!("URL válida");
    };
    let resultado = contexto.consultar(&url, &ControlProceso::nuevo());
    assert!(
        matches!(resultado, Err(Error::ConsultaSinRespuesta { .. })),
        "{resultado:?}"
    );
}

/// yt-dlp simulado para C1: con la plantilla de siempre dice que el archivo
/// ya estaba; con la que lleva el identificador lo descarga con ese nombre.
/// Anota cada plantilla `-o` que recibe.
struct EjecutorDeNombres {
    carpeta: PathBuf,
    rutas_finales: PathBuf,
    plantillas: Arc<Mutex<Vec<String>>>,
}

impl EjecutorYtDlp for EjecutorDeNombres {
    fn ejecutar(
        &self,
        orden: &OrdenYtDlp,
        receptor: ReceptorLineas,
        _control: &ControlProceso,
    ) -> Resultado<()> {
        let posicion = orden.argumentos.iter().position(|a| a == "-o");
        let plantilla = posicion
            .and_then(|p| orden.argumentos.get(p + 1))
            .map(|a| a.to_string_lossy().into_owned())
            .unwrap_or_default();
        bloquear(&self.plantillas).push(plantilla.clone());
        let final_ = if plantilla.contains("%(id)s") {
            self.carpeta.join("Big Buck Bunny [abc].mp3")
        } else {
            let ruta = self.carpeta.join("Big Buck Bunny.mp3");
            receptor(LineaSalida::Normal(format!(
                "[download] {} has already been downloaded",
                ruta.display()
            )));
            ruta
        };
        let _ = fs::write(&self.rutas_finales, final_.display().to_string());
        Ok(())
    }

    fn consultar(&self, _orden: &OrdenYtDlp, _control: &ControlProceso) -> Resultado<String> {
        Ok(String::new())
    }
}

/// Contexto con [`EjecutorDeNombres`] y una entrada del historial que dice
/// de qué URL salió «Big Buck Bunny.mp3».
fn con_historial_de(
    temporal: &tempfile::TempDir,
    url_anotada: &str,
) -> (Contexto, Arc<Mutex<Vec<String>>>) {
    let rutas_finales = temporal
        .path()
        .join("celtdv-datos")
        .join("tmp")
        .join(NOMBRE_ARCHIVO_RUTAS_FINALES);
    let plantillas: Arc<Mutex<Vec<String>>> = Arc::default();
    let ejecutor = EjecutorDeNombres {
        carpeta: temporal.path().to_path_buf(),
        rutas_finales,
        plantillas: Arc::clone(&plantillas),
    };
    let dependencias = Dependencias {
        ejecutor: Box::new(ejecutor),
        reloj: Box::new(crate::reloj::RelojFijo(1_796_515_200)),
        ..Dependencias::reales()
    };
    let Ok(contexto) =
        Contexto::desde_ejecutable_con(&temporal.path().join("celtdv"), dependencias)
    else {
        panic!("contexto");
    };
    let entrada = EntradaHistorial {
        fecha: 1,
        titulo: "Big Buck Bunny".into(),
        url: url_anotada.into(),
        formato: crate::historial::FormatoAnotado::Pedido(crate::argumentos::Formato::Audio),
        carpeta: temporal.path().to_path_buf(),
        archivos: vec![temporal.path().join("Big Buck Bunny.mp3")],
        resultado: crate::historial::ResultadoDescarga::Completada,
    };
    assert!(contexto.anotar_historial(entrada).is_ok());
    (contexto, plantillas)
}

/// C1: un archivo con el mismo nombre que salió de otra URL no cuenta como
/// ya descargado: se descarga con el identificador del vídeo en el nombre.
#[test]
fn un_archivo_de_otra_fuente_con_el_mismo_nombre_no_se_da_por_descargado() {
    let temporal = temporal();
    let (contexto, plantillas) = con_historial_de(&temporal, "https://otra.invalid/video");
    let Ok(descargado) = contexto.descargar(
        &peticion(temporal.path()),
        sin_lineas(),
        &ControlProceso::nuevo(),
    ) else {
        panic!("descarga simulada");
    };
    assert!(!descargado.ya_existia, "{descargado:?}");
    assert_eq!(
        descargado.archivos,
        vec![temporal.path().join("Big Buck Bunny [abc].mp3")]
    );
    let plantillas = bloquear(&plantillas).clone();
    assert_eq!(plantillas.len(), 2, "{plantillas:?}");
    assert!(plantillas[1].contains("%(id)s"), "{plantillas:?}");
}

/// C1: repetir la misma URL sí da «Ya estaba descargado», sin segunda
/// llamada a yt-dlp.
#[test]
fn repetir_la_misma_fuente_da_ya_descargado() {
    let temporal = temporal();
    let (contexto, plantillas) = con_historial_de(&temporal, "https://ejemplo.invalid/video");
    let Ok(descargado) = contexto.descargar(
        &peticion(temporal.path()),
        sin_lineas(),
        &ControlProceso::nuevo(),
    ) else {
        panic!("descarga simulada");
    };
    assert!(descargado.ya_existia, "{descargado:?}");
    assert_eq!(bloquear(&plantillas).len(), 1);
}
