//! Pruebas de `licencias`.

use super::*;
use std::path::PathBuf;

/// Raíz del repositorio: la carpeta de encima de la de xtask.
fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn empaquetado() -> Empaquetado {
    match leer(TEXTO_DEL_EMPAQUETADO) {
        Ok(e) => e,
        Err(e) => panic!("empaquetado.toml no válido: {e}"),
    }
}

/// `empaquetado.toml` con `antes` sustituido por `despues`; falla si
/// `antes` no está.
fn empaquetado_con(antes: &str, despues: &str) -> String {
    assert!(TEXTO_DEL_EMPAQUETADO.contains(antes), "falta {antes:?}");
    TEXTO_DEL_EMPAQUETADO.replacen(antes, despues, 1)
}

const HUELLA_DE_YT_DLP: &str = "7e12e5df4bae12cb21581ba157ced20e1986a0508dd10d0e8a4ab9a4cf94e85c";
const ORIGEN_DE_YT_DLP: &str = "origen = \"recursos/licencias/yt-dlp-LICENSE.txt\"";

#[test]
fn las_cinco_licencias_del_repositorio_coinciden_con_su_huella() {
    let empaquetado = empaquetado();
    assert_eq!(empaquetado.licencias.len(), 5);
    for licencia in &empaquetado.licencias {
        let Ok(bytes) = fs::read(raiz().join(&licencia.origen)) else {
            panic!("falta {}", licencia.origen);
        };
        assert!(comprobar(licencia, &bytes).is_ok(), "{}", licencia.archivo);
    }
}

#[test]
fn un_texto_con_un_byte_cambiado_no_coincide() {
    let empaquetado = empaquetado();
    let Some(licencia) = empaquetado.licencias.first() else {
        panic!("sin licencias");
    };
    let Ok(mut bytes) = fs::read(raiz().join(&licencia.origen)) else {
        panic!("falta {}", licencia.origen);
    };
    let Some(primero) = bytes.first_mut() else {
        panic!("texto vacío");
    };
    *primero ^= 1;
    assert!(comprobar(licencia, &bytes).is_err());
}

#[test]
fn una_huella_mal_escrita_se_rechaza() {
    let texto = empaquetado_con(HUELLA_DE_YT_DLP, "7e12e5df");
    assert!(leer(&texto).is_err());
}

#[test]
fn un_origen_fuera_de_la_carpeta_de_licencias_se_rechaza() {
    for origen in [
        "origen = \"LICENSE\"",
        "origen = \"recursos/licencias/../../LICENSE\"",
        "origen = \"recursos/licencias/\"",
        "origen = \"recursos/yt-dlp-public.key\"",
    ] {
        let texto = empaquetado_con(ORIGEN_DE_YT_DLP, origen);
        assert!(leer(&texto).is_err(), "debería rechazar {origen}");
    }
}

#[test]
fn una_licencia_sin_huella_se_rechaza() {
    let texto = empaquetado_con(&format!("sha256 = \"{HUELLA_DE_YT_DLP}\""), "");
    assert!(leer(&texto).is_err());
}

#[test]
fn copiar_deja_las_licencias_fijadas_y_la_carpeta_del_paquete_las_acepta() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let destino = temporal.path().join("licencias");
    let empaquetado = empaquetado();
    assert!(copiar(&raiz(), &empaquetado, &destino).is_ok());
    assert!(comprobar_carpeta(&empaquetado, &destino).is_ok());
}

#[test]
fn copiar_no_escribe_un_texto_que_no_coincide() {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let raiz_falsa = temporal.path().join("repositorio");
    let carpeta = raiz_falsa.join(CARPETA_DEL_REPOSITORIO);
    assert!(fs::create_dir_all(&carpeta).is_ok());
    let empaquetado = empaquetado();
    for licencia in &empaquetado.licencias {
        assert!(fs::write(raiz_falsa.join(&licencia.origen), b"otro texto").is_ok());
    }
    let destino = temporal.path().join("licencias");
    assert!(copiar(&raiz_falsa, &empaquetado, &destino).is_err());
    let escritos = fs::read_dir(&destino).map(Iterator::count).unwrap_or(0);
    assert_eq!(escritos, 0);
}

#[test]
fn la_carpeta_del_paquete_con_una_licencia_cambiada_que_falta_o_que_sobra_se_rechaza() {
    let empaquetado = empaquetado();
    let preparar = || {
        let Ok(temporal) = tempfile::tempdir() else {
            panic!("carpeta temporal");
        };
        let destino = temporal.path().join("licencias");
        assert!(copiar(&raiz(), &empaquetado, &destino).is_ok());
        (temporal, destino)
    };
    let Some(primera) = empaquetado.licencias.first() else {
        panic!("sin licencias");
    };

    let (_cambiada, destino) = preparar();
    assert!(fs::write(destino.join(&primera.archivo), b"otro texto").is_ok());
    assert!(comprobar_carpeta(&empaquetado, &destino).is_err());

    let (_falta, destino) = preparar();
    assert!(fs::remove_file(destino.join(&primera.archivo)).is_ok());
    assert!(comprobar_carpeta(&empaquetado, &destino).is_err());

    let (_sobra, destino) = preparar();
    assert!(fs::write(destino.join("otra-LICENSE.txt"), b"x").is_ok());
    assert!(comprobar_carpeta(&empaquetado, &destino).is_err());
}

/// Las licencias no se descargan: ni el módulo de licencias ni el de
/// empaquetar nombran el descargador.
#[test]
fn las_licencias_no_se_descargan_al_empaquetar() {
    for (nombre, fuente) in [
        ("licencias.rs", include_str!("../licencias.rs")),
        ("empaquetar.rs", include_str!("../empaquetar.rs")),
    ] {
        for nombre_de_la_red in ["DescargadorHttps", "FuenteDePaquetes", "descargar("] {
            assert!(
                !fuente.contains(nombre_de_la_red),
                "{nombre} nombra {nombre_de_la_red}"
            );
        }
    }
}
