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
    let borrados = borrar(&[destino], temporal.path());
    assert_eq!(borrados.len(), 3);
    assert!(ajeno.exists());
}

/// Y7: un destino fuera de la carpeta de la descarga no se borra, tampoco
/// si llega con `..`; uno dentro, sí.
#[test]
fn no_se_borra_nada_fuera_de_la_carpeta_de_destino() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let carpeta = temporal.path().join("destino");
    let ajena = temporal.path().join("ajena");
    assert!(fs::create_dir(&carpeta).is_ok() && fs::create_dir(&ajena).is_ok());
    let fuera = ajena.join("importante.mkv");
    let fuera_con_puntos = carpeta.join("..").join("ajena").join("otro.mkv");
    let dentro = carpeta.join("v.mkv");
    for archivo in [&fuera, &ajena.join("otro.mkv"), &dentro] {
        assert!(fs::write(archivo, b"x").is_ok());
    }
    let borrados = borrar(&[fuera.clone(), fuera_con_puntos, dentro.clone()], &carpeta);
    assert_eq!(borrados, vec![dentro.clone()]);
    assert!(fuera.exists());
    assert!(ajena.join("otro.mkv").exists());
    assert!(!dentro.exists());
}
