//! Pruebas de `descargado`.

use super::*;

#[test]
fn reconoce_el_aviso_de_archivo_ya_descargado() {
    assert!(anuncia_ya_descargado(
        "[download] Big Buck Bunny [360p30].mkv has already been downloaded"
    ));
    assert!(anuncia_ya_descargado(
        "[download] Vídeos/a [1080p60].mkv has already been downloaded\r\n"
    ));
    assert!(anuncia_ya_descargado(
        "[download] The file has already been downloaded"
    ));
}

#[test]
fn las_demas_lineas_no_son_el_aviso() {
    for linea in [
        "[download] Destination: /tmp/a.mkv",
        "[download]  45.0% of 10.00MiB at 1.00MiB/s ETA 00:05",
        "has already been downloaded",
        "[info] a.mkv has already been downloaded",
        "[download] a.mkv has already been downloaded and merged",
        "",
    ] {
        assert!(!anuncia_ya_descargado(linea), "{linea}");
    }
}

fn entrada(url: &str, archivo: &str) -> EntradaHistorial {
    EntradaHistorial {
        fecha: 1,
        titulo: "Big Buck Bunny".into(),
        url: url.into(),
        formato: crate::historial::FormatoAnotado::Pedido(crate::argumentos::Formato::Audio),
        carpeta: PathBuf::from("d"),
        archivos: vec![PathBuf::from(archivo)],
        resultado: crate::historial::ResultadoDescarga::Completada,
    }
}

/// C1: el mismo nombre de otra URL, o que el historial no conoce, es de
/// otra fuente; el de la misma URL, no.
#[test]
fn la_fuente_se_decide_con_el_historial() {
    let archivos = [PathBuf::from("d/Big Buck Bunny.mp3")];
    let de_vimeo = [entrada(
        "https://player.vimeo.com/video/1",
        "d/Big Buck Bunny.mp3",
    )];
    assert!(es_de_otra_fuente(
        &archivos,
        "https://archive.org/details/x",
        &de_vimeo
    ));
    assert!(!es_de_otra_fuente(
        &archivos,
        "https://player.vimeo.com/video/1",
        &de_vimeo
    ));
    assert!(es_de_otra_fuente(
        &archivos,
        "https://player.vimeo.com/video/1",
        &[]
    ));
    let otro_archivo = [entrada("https://player.vimeo.com/video/1", "d/Otro.mp3")];
    assert!(es_de_otra_fuente(
        &archivos,
        "https://player.vimeo.com/video/1",
        &otro_archivo
    ));
    assert!(!es_de_otra_fuente(
        &[],
        "https://archive.org/details/x",
        &de_vimeo
    ));
}

/// C1 y C3: el historial guarda las rutas sin el prefijo extendido de
/// Windows, y yt-dlp puede darlas con él; son el mismo archivo.
#[test]
fn el_prefijo_extendido_no_cambia_la_fuente() {
    let unidad = ["C", r":\"].concat();
    let normal = format!(r"{unidad}d\Big Buck Bunny.mp3");
    let extendida = [PathBuf::from(format!(r"\\?\{normal}"))];
    let historial = [entrada("https://archive.org/details/x", &normal)];
    assert!(!es_de_otra_fuente(
        &extendida,
        "https://archive.org/details/x",
        &historial
    ));
}
