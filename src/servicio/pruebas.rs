//! Pruebas de `servicio` que no necesitan yt-dlp.

use super::*;

/// Lo que llega a la ventana con las líneas dadas.
fn lo_que_llega(lineas: Vec<LineaSalida>, archivo: &Path) -> (Vec<LineaSalida>, Vec<PathBuf>) {
    let recibidas: Arc<Mutex<Vec<LineaSalida>>> = Arc::default();
    let copia = Arc::clone(&recibidas);
    let receptor: ReceptorLineas = Arc::new(move |linea| bloquear(&copia).push(linea));
    let destinos: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    let filtro = receptor_de_la_descarga(receptor, archivo.to_path_buf(), Arc::clone(&destinos));
    for linea in lineas {
        filtro(linea);
    }
    let recibidas = bloquear(&recibidas).clone();
    let destinos = bloquear(&destinos).clone();
    (recibidas, destinos)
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
