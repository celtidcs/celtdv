//! Pruebas de `historial`.

use super::*;
use crate::argumentos::Formato;

const AHORA: u64 = 1_796_515_200;

fn entrada(titulo: &str) -> EntradaHistorial {
    EntradaHistorial {
        fecha: 1_796_515_200,
        titulo: titulo.into(),
        url: "https://ejemplo.org/v".into(),
        formato: FormatoAnotado::Pedido(Formato::Audio),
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
    let (mut historial, aviso) = Historial::cargar(temporal.path(), AHORA);
    assert!(aviso.is_none());
    assert!(historial.anotar(entrada("uno")).is_ok());
    assert!(historial.anotar(entrada("dos")).is_ok());
    let (recargado, aviso) = Historial::cargar(temporal.path(), AHORA);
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
    let (historial, aviso) = Historial::cargar(temporal.path(), AHORA);
    assert!(matches!(aviso, Some(Error::HistorialDanado { .. })));
    assert!(historial.entradas().is_empty());
    assert!(temporal
        .path()
        .join(format!("historial.json.danado-{AHORA}"))
        .exists());
}

#[test]
fn version_desconocida_se_trata_como_danada() {
    let texto = r#"{"version": 99, "entradas": []}"#;
    assert!(matches!(
        analizar(texto, Path::new("h.json")),
        Err(Error::HistorialVersionDesconocida { version: 99, .. })
    ));
}

#[test]
fn un_historial_de_la_version_1_se_sigue_leyendo() {
    let texto = r#"{"version": 1, "entradas": [
        {"fecha": 5, "titulo": "uno", "url": "https://ejemplo.org/1",
         "formato": "Vídeo, 720p", "carpeta": "salida", "archivos": ["salida/a.mkv"],
         "resultado": "completada"},
        {"fecha": 6, "titulo": "dos", "url": "https://ejemplo.org/2",
         "formato": "Audio mp3", "carpeta": "salida", "archivos": [],
         "resultado": {"fallida": "sin red"}}
    ]}"#;
    let Ok(entradas) = analizar(texto, Path::new("h.json")) else {
        panic!("la versión 1 debía leerse");
    };
    assert_eq!(entradas.len(), 2);
    assert_eq!(
        entradas[0].formato,
        FormatoAnotado::DescritoEnVersion1("Vídeo, 720p".into())
    );
    assert_eq!(entradas[0].archivos, vec![PathBuf::from("salida/a.mkv")]);
    assert_eq!(entradas[0].resultado, ResultadoDescarga::Completada);
    assert_eq!(
        entradas[1].resultado,
        ResultadoDescarga::Fallida {
            mensaje: "sin red".into()
        }
    );
}

#[test]
fn se_guarda_en_la_version_2_con_el_formato_tipado() {
    let mut fallida = entrada("dos");
    fallida.formato =
        FormatoAnotado::Pedido(Formato::Video(crate::argumentos::Calidad::Maxima(720)));
    fallida.resultado = ResultadoDescarga::Fallida {
        mensaje: "sin red".into(),
    };
    let entradas = vec![entrada("uno"), fallida];
    let Ok(texto) = serializar(&entradas, Path::new("h.json")) else {
        panic!("serializar");
    };
    assert!(texto.contains("\"version\": 2"), "{texto}");
    let Ok(leidas) = analizar(&texto, Path::new("h.json")) else {
        panic!("releer");
    };
    assert_eq!(leidas, entradas);
}

#[test]
fn borrar_vacia_el_archivo() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let (mut historial, _) = Historial::cargar(temporal.path(), AHORA);
    assert!(historial.anotar(entrada("uno")).is_ok());
    assert!(historial.borrar().is_ok());
    let (recargado, _) = Historial::cargar(temporal.path(), AHORA);
    assert!(recargado.entradas().is_empty());
}

#[test]
fn lo_ya_descargado_se_guarda_con_su_ruta_y_se_lee_igual() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let mut ya = entrada("ya");
    ya.resultado = ResultadoDescarga::YaDescargada;
    let (mut historial, _) = Historial::cargar(temporal.path(), AHORA);
    assert!(historial.anotar(ya.clone()).is_ok());
    let Ok(texto) = fs::read_to_string(temporal.path().join(NOMBRE_ARCHIVO)) else {
        panic!("historial escrito");
    };
    assert!(texto.contains("\"ya_descargada\""), "{texto}");
    let (recargado, aviso) = Historial::cargar(temporal.path(), AHORA);
    assert!(aviso.is_none());
    assert_eq!(recargado.entradas(), &[ya]);
}

#[test]
fn un_historial_anterior_sin_ya_descargada_se_sigue_leyendo() {
    let texto = r#"{"version": 1, "entradas": [{"fecha": 0, "titulo": "t",
        "url": "https://ejemplo.org/v", "formato": "Vídeo, 720p", "carpeta": "salida",
        "archivos": [], "resultado": "completada"}]}"#;
    let Ok(entradas) = analizar(texto, Path::new("h.json")) else {
        panic!("historial de la versión anterior");
    };
    assert_eq!(entradas[0].resultado, ResultadoDescarga::Completada);
}

/// Y25: dos historiales dañados seguidos no se pisan al apartarlos.
#[test]
fn cada_historial_danado_se_aparta_con_su_propio_nombre() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let archivo = temporal.path().join(NOMBRE_ARCHIVO);
    assert!(fs::write(&archivo, "{primero").is_ok());
    let _ = Historial::cargar(temporal.path(), AHORA);
    assert!(fs::write(&archivo, "{segundo").is_ok());
    let _ = Historial::cargar(temporal.path(), AHORA + 1);
    let leer = |segundos: u64| {
        fs::read_to_string(
            temporal
                .path()
                .join(format!("historial.json.danado-{segundos}")),
        )
        .unwrap_or_default()
    };
    assert_eq!(leer(AHORA), "{primero");
    assert_eq!(leer(AHORA + 1), "{segundo");
}

/// Y25: un historial que no se puede leer (aquí, una carpeta con su
/// nombre) no se aparta ni se sobrescribe.
#[test]
fn un_historial_ilegible_no_se_aparta_ni_se_sobrescribe() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let archivo = temporal.path().join(NOMBRE_ARCHIVO);
    assert!(fs::create_dir(&archivo).is_ok());
    let (mut historial, aviso) = Historial::cargar(temporal.path(), AHORA);
    assert!(matches!(aviso, Some(Error::Disco { .. })), "{aviso:?}");
    assert!(archivo.is_dir(), "no se aparta");
    assert!(matches!(
        historial.anotar(entrada("uno")),
        Err(Error::HistorialSinLeer { .. })
    ));
    assert!(archivo.is_dir(), "no se sobrescribe");
}
