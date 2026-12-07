//! Pruebas de `extraccion`.

use super::*;
use std::io::Write;

const ESPERADOS: &[BinarioEsperado] = &[
    BinarioEsperado {
        nombre_en_paquete: "ffmpeg",
        nombre_instalado: "ffmpeg",
    },
    BinarioEsperado {
        nombre_en_paquete: "ffprobe",
        nombre_instalado: "ffprobe",
    },
];

#[test]
fn solo_cuenta_el_ultimo_componente() {
    let ruta = Path::new("ffmpeg-n8").join("bin").join("ffmpeg");
    assert!(binario_para_entrada(&ruta, ESPERADOS).is_some());
    let doc = Path::new("ffmpeg-n8").join("doc").join("ffmpeg.html");
    assert!(binario_para_entrada(&doc, ESPERADOS).is_none());
}

#[test]
fn zip_con_recorrido_de_rutas_escribe_solo_el_nombre_fijo() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta_zip = temporal.path().join("paquete.zip");
    let destino = temporal.path().join("bin");
    assert!(std::fs::create_dir(&destino).is_ok());
    {
        let Ok(archivo) = File::create(&ruta_zip) else {
            panic!("crear zip");
        };
        let mut zip = zip::ZipWriter::new(archivo);
        let opciones = zip::write::SimpleFileOptions::default();
        assert!(zip.start_file("../../fuera/ffmpeg", opciones).is_ok());
        assert!(zip.write_all(b"binario-ffmpeg").is_ok());
        assert!(zip.start_file("x/bin/ffprobe", opciones).is_ok());
        assert!(zip.write_all(b"binario-ffprobe").is_ok());
        assert!(zip.start_file("x/LEEME.txt", opciones).is_ok());
        assert!(zip.write_all(b"otro").is_ok());
        assert!(zip.finish().is_ok());
    }
    let resultado = extraer_de_zip(&ruta_zip, &destino, ESPERADOS, "");
    assert!(resultado.is_ok(), "{resultado:?}");
    assert_eq!(
        std::fs::read(destino.join("ffmpeg")).ok(),
        Some(b"binario-ffmpeg".to_vec())
    );
    assert!(destino.join("ffprobe").exists());
    assert!(!temporal.path().join("fuera").exists());
    assert!(!destino.join("LEEME.txt").exists());
}

#[test]
fn zip_sin_un_binario_esperado_es_error() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta_zip = temporal.path().join("paquete.zip");
    {
        let Ok(archivo) = File::create(&ruta_zip) else {
            panic!("crear zip");
        };
        let mut zip = zip::ZipWriter::new(archivo);
        let opciones = zip::write::SimpleFileOptions::default();
        assert!(zip.start_file("bin/ffmpeg", opciones).is_ok());
        assert!(zip.write_all(b"x").is_ok());
        assert!(zip.finish().is_ok());
    }
    let resultado = extraer_de_zip(&ruta_zip, temporal.path(), ESPERADOS, "");
    assert!(matches!(resultado, Err(Error::BinarioAusente { .. })));
}

#[test]
fn tar_extrae_solo_archivos_normales_con_nombre_fijo() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta_tar = temporal.path().join("paquete.tar");
    let destino = temporal.path().join("bin");
    assert!(std::fs::create_dir(&destino).is_ok());
    {
        let Ok(archivo) = File::create(&ruta_tar) else {
            panic!("crear tar");
        };
        let mut tar = tar::Builder::new(archivo);
        for (nombre, contenido) in [
            ("ffmpeg-n8/bin/ffmpeg", &b"uno"[..]),
            ("ffmpeg-n8/bin/ffprobe", &b"dos"[..]),
        ] {
            let mut cabecera = tar::Header::new_gnu();
            cabecera.set_size(contenido.len() as u64);
            cabecera.set_mode(0o644);
            cabecera.set_cksum();
            assert!(tar.append_data(&mut cabecera, nombre, contenido).is_ok());
        }
        assert!(tar.finish().is_ok());
    }
    let resultado = extraer_de_tar(&ruta_tar, &destino, ESPERADOS, ".nuevo");
    assert!(resultado.is_ok(), "{resultado:?}");
    assert_eq!(
        std::fs::read(destino.join("ffprobe.nuevo")).ok(),
        Some(b"dos".to_vec())
    );
}
