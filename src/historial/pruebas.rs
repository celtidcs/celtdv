//! Pruebas de `historial`.

use super::*;

fn entrada(titulo: &str) -> EntradaHistorial {
    EntradaHistorial {
        fecha: 1_796_515_200,
        titulo: titulo.into(),
        url: "https://ejemplo.org/v".into(),
        formato: "Vídeo 720p".into(),
        carpeta: PathBuf::from("salida"),
        archivos: vec![PathBuf::from("salida").join("v.mp4")],
        resultado: ResultadoDescarga::Completada,
    }
}

#[test]
fn se_conserva_entre_arranques() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let (mut historial, aviso) = Historial::cargar(temporal.path());
    assert!(aviso.is_none());
    assert!(historial.anotar(entrada("uno")).is_ok());
    assert!(historial.anotar(entrada("dos")).is_ok());
    let (recargado, aviso) = Historial::cargar(temporal.path());
    assert!(aviso.is_none());
    assert_eq!(recargado.entradas(), historial.entradas());
    assert!(!temporal.path().join("historial.json.nuevo").exists());
}

#[test]
fn archivo_danado_no_impide_arrancar_y_se_aparta() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    assert!(fs::write(temporal.path().join(NOMBRE_ARCHIVO), "{roto").is_ok());
    let (historial, aviso) = Historial::cargar(temporal.path());
    assert!(matches!(aviso, Some(Error::HistorialDanado { .. })));
    assert!(historial.entradas().is_empty());
    assert!(temporal.path().join("historial.json.danado").exists());
}

#[test]
fn version_desconocida_se_trata_como_danada() {
    let texto = r#"{"version": 99, "entradas": []}"#;
    assert!(analizar(texto, Path::new("h.json")).is_err());
}

#[test]
fn borrar_vacia_el_archivo() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let (mut historial, _) = Historial::cargar(temporal.path());
    assert!(historial.anotar(entrada("uno")).is_ok());
    assert!(historial.borrar().is_ok());
    let (recargado, _) = Historial::cargar(temporal.path());
    assert!(recargado.entradas().is_empty());
}
