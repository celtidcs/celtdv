//! Pruebas de `estado`.

use super::*;

#[test]
fn escribe_y_lee_el_mismo_estado() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let estado = EstadoComponente {
        version: Some("2026.12.06".into()),
        sha256: Some("a".repeat(64)),
        ultima_comprobacion: Some(1_796_515_200),
        archivo: Some("yt-dlp_linux".into()),
    };
    assert!(escribir(temporal.path(), Componente::YtDlp, &estado).is_ok());
    assert_eq!(leer(temporal.path(), Componente::YtDlp), estado);
}

#[test]
fn estado_ausente_o_danado_es_vacio() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    assert_eq!(
        leer(temporal.path(), Componente::Ffmpeg),
        EstadoComponente::default()
    );
    assert!(fs::write(ruta(temporal.path(), Componente::Ffmpeg), "no = [toml").is_ok());
    assert_eq!(
        leer(temporal.path(), Componente::Ffmpeg),
        EstadoComponente::default()
    );
}

fn instalado(version: &str, archivo: Option<&str>) -> EstadoComponente {
    EstadoComponente {
        version: Some(version.into()),
        archivo: archivo.map(str::to_string),
        ..EstadoComponente::default()
    }
}

#[test]
fn la_version_visible_de_ffmpeg_sale_del_nombre_del_archivo() {
    let ffmpeg = |archivo| instalado(ETIQUETA_SIN_VERSION, Some(archivo)).version_visible();
    assert_eq!(
        ffmpeg("ffmpeg-n8.1-latest-linux64-gpl-8.1.tar.xz").as_deref(),
        Some("n8.1")
    );
    assert_eq!(
        ffmpeg("ffmpeg-n8.1-latest-win64-gpl-8.1.zip").as_deref(),
        Some("n8.1")
    );
}

#[test]
fn sin_nombre_de_archivo_o_con_otra_etiqueta_se_muestra_la_etiqueta() {
    assert_eq!(
        instalado(ETIQUETA_SIN_VERSION, None)
            .version_visible()
            .as_deref(),
        Some(ETIQUETA_SIN_VERSION)
    );
    assert_eq!(
        instalado(ETIQUETA_SIN_VERSION, Some("latest-linux64.tar.xz"))
            .version_visible()
            .as_deref(),
        Some(ETIQUETA_SIN_VERSION)
    );
    assert_eq!(
        instalado("2026.12.06", Some("yt-dlp_linux"))
            .version_visible()
            .as_deref(),
        Some("2026.12.06")
    );
    assert_eq!(EstadoComponente::default().version_visible(), None);
}

#[test]
fn un_estado_de_la_version_anterior_sin_archivo_se_sigue_leyendo() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let anterior = "version = \"latest\"\nsha256 = \"abc\"\nultima_comprobacion = 1\n";
    assert!(fs::write(ruta(temporal.path(), Componente::Ffmpeg), anterior).is_ok());
    let leido = leer(temporal.path(), Componente::Ffmpeg);
    assert_eq!(leido.version.as_deref(), Some("latest"));
    assert_eq!(leido.archivo, None);
}
