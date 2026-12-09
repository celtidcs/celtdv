//! Pruebas de `escritorio`.

use super::*;
use std::io::Read;

use flate2::read::ZlibDecoder;

/// Trozos de un PNG: (tipo, datos), comprobando su CRC.
fn trozos(png: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    assert_eq!(png.get(..8), Some(&FIRMA_PNG[..]), "firma PNG");
    let mut resto = &png[8..];
    let mut encontrados = Vec::new();
    while !resto.is_empty() {
        let longitud = u32::from_be_bytes(resto[..4].try_into().expect("longitud")) as usize;
        let tipo: [u8; 4] = resto[4..8].try_into().expect("tipo");
        let datos = resto[8..8 + longitud].to_vec();
        let crc = u32::from_be_bytes(resto[8 + longitud..12 + longitud].try_into().expect("crc"));
        let mut calculado = Crc::new();
        calculado.update(&tipo);
        calculado.update(&datos);
        assert_eq!(crc, calculado.sum(), "CRC de {tipo:?}");
        encontrados.push((tipo, datos));
        resto = &resto[12 + longitud..];
    }
    encontrados
}

#[test]
fn el_icono_png_es_el_de_la_ventana_a_256_pixeles() {
    let png = icono_png().expect("PNG");
    let trozos = trozos(&png);
    let tipos: Vec<&[u8; 4]> = trozos.iter().map(|(t, _)| t).collect();
    assert_eq!(tipos, vec![b"IHDR", b"IDAT", b"IEND"]);
    let cabecera = &trozos[0].1;
    assert_eq!(&cabecera[..4], &LADO_DEL_ICONO.to_be_bytes());
    assert_eq!(&cabecera[4..8], &LADO_DEL_ICONO.to_be_bytes());
    assert_eq!(&cabecera[8..], &[BITS_POR_CANAL, COLOR_RGBA, 0, 0, 0]);
    let mut filas = Vec::new();
    ZlibDecoder::new(&trozos[1].1[..])
        .read_to_end(&mut filas)
        .expect("IDAT");
    let pixeles = icono::rgba(LADO_DEL_ICONO);
    let por_fila = LADO_DEL_ICONO as usize * BYTES_POR_PIXEL;
    assert_eq!(filas.len(), pixeles.len() + LADO_DEL_ICONO as usize);
    for (n, fila) in filas.chunks(por_fila + 1).enumerate() {
        assert_eq!(fila[0], FILTRO_NINGUNO);
        assert_eq!(&fila[1..], &pixeles[n * por_fila..(n + 1) * por_fila]);
    }
}

#[test]
fn la_entrada_de_escritorio_lleva_el_app_id_de_la_ventana() {
    let texto = entrada();
    let lineas: Vec<&str> = texto.lines().collect();
    assert_eq!(lineas.first(), Some(&"[Desktop Entry]"));
    for esperada in [
        "Type=Application".to_string(),
        format!("Icon={ID_DE_LA_APLICACION}"),
        format!("StartupWMClass={ID_DE_LA_APLICACION}"),
        format!("Exec={}", crate::empaquetar::NOMBRE),
        format!("Name={}", celtdv::textos::TITULO),
    ] {
        assert!(lineas.contains(&esperada.as_str()), "falta {esperada}");
    }
    assert_eq!(
        nombre_de_la_entrada(),
        format!("{ID_DE_LA_APLICACION}.desktop")
    );
    assert_eq!(nombre_del_icono(), format!("{ID_DE_LA_APLICACION}.png"));
}

#[test]
fn comprobar_acepta_lo_escrito_y_rechaza_lo_que_falta_o_cambia() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    assert!(comprobar(temporal.path()).is_err(), "sin archivos");
    escribir(temporal.path()).expect("escribir");
    assert!(comprobar(temporal.path()).is_ok());
    let entrada_ruta = temporal.path().join(nombre_de_la_entrada());
    fs::write(&entrada_ruta, entrada().replace("Icon=", "Icon=otro")).expect("cambiar");
    assert!(comprobar(temporal.path()).is_err());
}

#[test]
fn comprobar_rechaza_un_icono_cambiado_o_que_falta() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    escribir(temporal.path()).expect("escribir");
    let icono_ruta = temporal.path().join(nombre_del_icono());
    let mut cambiado = fs::read(&icono_ruta).expect("leer el icono");
    let ultimo = cambiado.len() - 1;
    cambiado[ultimo] ^= 1;
    fs::write(&icono_ruta, &cambiado).expect("cambiar el icono");
    assert!(comprobar(temporal.path()).is_err(), "icono cambiado");
    fs::remove_file(&icono_ruta).expect("borrar el icono");
    assert!(comprobar(temporal.path()).is_err(), "sin icono");
}
