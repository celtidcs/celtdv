//! Pruebas de `extraccion`.

use super::*;
use std::io::Write;

/// Límite que no se alcanza en las pruebas que no tratan de él.
const SIN_LIMITE: u64 = u64::MAX - 1;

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
    let resultado = extraer_de_zip(&ruta_zip, &destino, ESPERADOS, "", SIN_LIMITE);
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
    let resultado = extraer_de_zip(&ruta_zip, temporal.path(), ESPERADOS, "", SIN_LIMITE);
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
    let resultado = extraer_de_tar(&ruta_tar, &destino, ESPERADOS, ".nuevo", SIN_LIMITE);
    assert!(resultado.is_ok(), "{resultado:?}");
    assert_eq!(
        std::fs::read(destino.join("ffprobe.nuevo")).ok(),
        Some(b"dos".to_vec())
    );
}

/// Un tar con `ffmpeg` y `ffprobe` de los tamaños dados, en memoria.
fn tar_con(ffmpeg: usize, ffprobe: usize) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (nombre, tamano) in [("x/bin/ffmpeg", ffmpeg), ("x/bin/ffprobe", ffprobe)] {
        let contenido = vec![b'b'; tamano];
        let mut cabecera = tar::Header::new_gnu();
        cabecera.set_size(tamano as u64);
        cabecera.set_mode(0o644);
        cabecera.set_cksum();
        assert!(tar
            .append_data(&mut cabecera, nombre, &contenido[..])
            .is_ok());
    }
    let Ok(bytes) = tar.into_inner() else {
        panic!("tar en memoria");
    };
    bytes
}

/// Y6: un binario que pasa del límite no se extrae ni queda a medias; uno
/// justo en el límite, sí.
#[test]
fn zip_con_un_binario_mayor_que_el_limite_es_error_y_no_deja_nada() {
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
        assert!(zip.write_all(&[b'a'; 10]).is_ok());
        assert!(zip.start_file("bin/ffprobe", opciones).is_ok());
        assert!(zip.write_all(&[b'a'; 11]).is_ok());
        assert!(zip.finish().is_ok());
    }
    let destino = temporal.path().join("bin");
    assert!(std::fs::create_dir(&destino).is_ok());
    let resultado = extraer_de_zip(&ruta_zip, &destino, ESPERADOS, "", 10);
    assert!(
        matches!(resultado, Err(Error::BinarioDemasiadoGrande { .. })),
        "{resultado:?}"
    );
    assert!(!destino.join("ffprobe").exists(), "no queda a medias");
    assert!(extraer_de_zip(&ruta_zip, &destino, ESPERADOS, "", 11).is_ok());
}

#[test]
fn tar_con_un_binario_mayor_que_el_limite_es_error_y_no_deja_nada() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta_tar = temporal.path().join("paquete.tar");
    assert!(std::fs::write(&ruta_tar, tar_con(5, 20)).is_ok());
    let resultado = extraer_de_tar(&ruta_tar, temporal.path(), ESPERADOS, ".nuevo", 19);
    assert!(matches!(
        resultado,
        Err(Error::BinarioDemasiadoGrande { .. })
    ));
    assert!(!temporal.path().join("ffprobe.nuevo").exists());
}

/// Lector sin fin que falla la prueba si le piden más de `permitidos` bytes.
struct LectorVigilado {
    servidos: u64,
    permitidos: u64,
}

impl Read for LectorVigilado {
    fn read(&mut self, bufer: &mut [u8]) -> io::Result<usize> {
        let pedidos = u64::try_from(bufer.len()).unwrap_or(u64::MAX);
        self.servidos = self.servidos.saturating_add(pedidos);
        assert!(
            self.servidos <= self.permitidos,
            "se leyó más allá del tope: {} bytes",
            self.servidos
        );
        bufer.fill(b'a');
        Ok(bufer.len())
    }
}

/// Y6: la copia deja de leer en cuanto pasa del tope, aunque el contenido
/// no acabe nunca (no se descomprime entero para luego rechazarlo).
#[test]
fn la_copia_no_lee_mas_alla_del_tope() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let tope = 10;
    let mut origen = LectorVigilado {
        servidos: 0,
        permitidos: tope + 1,
    };
    let resultado = copiar_a_destino(&mut origen, temporal.path(), &ESPERADOS[0], "", tope);
    assert!(
        matches!(resultado, Err(Error::BinarioDemasiadoGrande { .. })),
        "{resultado:?}"
    );
    assert!(
        !temporal.path().join("ffmpeg").exists(),
        "no queda a medias"
    );
}

/// Y6: el tar.xz se extrae sin dejar un tar intermedio en disco y con el
/// mismo límite.
#[test]
fn tar_xz_se_extrae_sin_tar_intermedio_y_con_limite() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let mut comprimido = Vec::new();
    assert!(lzma_rs::xz_compress(&mut &tar_con(3, 4)[..], &mut comprimido).is_ok());
    let ruta_xz = temporal.path().join("paquete.tar.xz");
    assert!(std::fs::write(&ruta_xz, &comprimido).is_ok());
    let destino = temporal.path().join("bin");
    assert!(std::fs::create_dir(&destino).is_ok());
    let resultado = extraer_de_tar_xz(&ruta_xz, &destino, ESPERADOS, "", 4);
    assert!(resultado.is_ok(), "{resultado:?}");
    assert_eq!(
        std::fs::read(destino.join("ffprobe")).ok(),
        Some(vec![b'b'; 4])
    );
    let Ok(lectura) = std::fs::read_dir(temporal.path()) else {
        panic!("listar");
    };
    assert_eq!(lectura.count(), 2, "solo el paquete y la carpeta bin");
    let resultado = extraer_de_tar_xz(&ruta_xz, &destino, ESPERADOS, ".nuevo", 3);
    assert!(matches!(
        resultado,
        Err(Error::BinarioDemasiadoGrande { .. })
    ));
}

/// Un xz dañado da un error de archivo comprimido, no un tar vacío.
#[test]
fn un_xz_danado_es_error_de_archivo_comprimido() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let ruta_xz = temporal.path().join("paquete.tar.xz");
    assert!(std::fs::write(&ruta_xz, b"no es xz").is_ok());
    let resultado = extraer_de_tar_xz(&ruta_xz, temporal.path(), ESPERADOS, "", SIN_LIMITE);
    assert!(
        matches!(resultado, Err(Error::ArchivoComprimido { .. })),
        "{resultado:?}"
    );
}
