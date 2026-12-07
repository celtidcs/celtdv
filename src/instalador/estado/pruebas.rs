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
