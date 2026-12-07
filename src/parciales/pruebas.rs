//! Pruebas de `parciales`.

use super::*;

#[test]
fn reconoce_la_linea_de_destino() {
    let linea = "[download] Destination: /tmp/salida/Vídeo.f137.mp4";
    assert_eq!(
        destino_en_linea(linea),
        Some(PathBuf::from("/tmp/salida/Vídeo.f137.mp4"))
    );
    assert_eq!(destino_en_linea("[download]  12.0% of 3.00MiB"), None);
    assert_eq!(destino_en_linea("[download] Destination: "), None);
}

#[test]
fn borra_solo_los_parciales_de_esa_descarga() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let destino = temporal.path().join("v.f137.mp4");
    let ajeno = temporal.path().join("otro.mp4.part");
    for archivo in [
        temporal.path().join("v.f137.mp4.part"),
        temporal.path().join("v.f137.mp4.ytdl"),
        temporal.path().join("v.f137.mp4.part-Frag3"),
        ajeno.clone(),
    ] {
        assert!(fs::write(&archivo, b"x").is_ok());
    }
    let borrados = borrar(&[destino]);
    assert_eq!(borrados.len(), 3);
    assert!(ajeno.exists());
}
