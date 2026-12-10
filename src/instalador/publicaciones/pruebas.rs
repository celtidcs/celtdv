//! Pruebas de `publicaciones`.

use super::*;
use crate::config::{por_defecto, Configuracion};
use crate::plataforma::Componente;

/// Extracto con la forma de la lista real de FFmpeg-Builds
/// (https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/checksums.sha256).
const LISTA_FFMPEG: &str = "\
8a68d7c3000000000000000000000000000000000000000000000000000000aa  ffmpeg-n8.1-latest-win64-gpl-8.1.zip
8a68d7c3000000000000000000000000000000000000000000000000000000bb  ffmpeg-n8.1-latest-win64-gpl-shared-8.1.zip
7b94b223000000000000000000000000000000000000000000000000000000cc  ffmpeg-n8.1-latest-linux64-gpl-8.1.tar.xz
7b94b223000000000000000000000000000000000000000000000000000000dd  ffmpeg-master-latest-win64-gpl.zip
";

fn configuracion() -> Configuracion {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    c
}

#[test]
fn la_etiqueta_sale_de_la_redireccion_de_la_ultima_publicacion() {
    let c = configuracion();
    let etiqueta = etiqueta_de_la_redireccion(
        c.componentes.de(Componente::YtDlp),
        Some("https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.06"),
    );
    assert_eq!(etiqueta.ok().as_deref(), Some("2026.12.06"));
    let etiqueta = etiqueta_de_la_redireccion(
        c.componentes.de(Componente::Ffmpeg),
        Some("https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/latest"),
    );
    assert_eq!(etiqueta.ok().as_deref(), Some("latest"));
}

#[test]
fn una_redireccion_ajena_o_ausente_se_rechaza() {
    let c = configuracion();
    for destino in [
        None,
        Some("https://github.com/otro/yt-dlp/releases/tag/2026.12.06"),
        Some("https://github.com/yt-dlp/yt-dlp/releases"),
        Some("https://github.com/yt-dlp/yt-dlp/releases/tag/"),
        Some("http://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.06"),
    ] {
        let resultado = etiqueta_de_la_redireccion(c.componentes.de(Componente::YtDlp), destino);
        assert!(resultado.is_err(), "debería rechazar {destino:?}");
    }
}

#[test]
fn etiqueta_con_recorrido_o_simbolos_de_direccion_se_rechaza() {
    let c = configuracion();
    let base = "https://github.com/yt-dlp/yt-dlp/releases/tag/";
    for etiqueta in [
        "..", "../otro", "a/b", "2026?x=1", "2026#x", "2026%2F", "a b",
    ] {
        let destino = format!("{base}{etiqueta}");
        let resultado =
            etiqueta_de_la_redireccion(c.componentes.de(Componente::YtDlp), Some(&destino));
        assert!(resultado.is_err(), "debería rechazar {etiqueta:?}");
    }
}

#[test]
fn etiqueta_sin_el_prefijo_configurado_se_rechaza() {
    let c = configuracion();
    let resultado = etiqueta_de_la_redireccion(
        c.componentes.de(Componente::Deno),
        Some("https://github.com/denoland/deno/releases/tag/2.9.8"),
    );
    assert!(resultado.is_err());
}

#[test]
fn el_comodin_elige_el_unico_archivo_de_la_lista_que_encaja() {
    let c = configuracion();
    let Ok(p) = publicacion(
        c.componentes.de(Componente::Ffmpeg),
        Plataforma::Windows,
        "latest".into(),
    ) else {
        panic!("publicación válida");
    };
    assert_eq!(
        p.url_lista_huellas.como_texto(),
        "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/checksums.sha256"
    );
    let Ok(e) = elegir(
        c.componentes.de(Componente::Ffmpeg),
        Plataforma::Windows,
        &p,
        LISTA_FFMPEG,
    ) else {
        panic!("debería encontrar el archivo");
    };
    assert_eq!(e.archivo, "ffmpeg-n8.1-latest-win64-gpl-8.1.zip");
    assert_eq!(
        e.url_archivo.como_texto(),
        "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-n8.1-latest-win64-gpl-8.1.zip"
    );
}

#[test]
fn con_comodin_sin_archivo_o_con_dos_es_error() {
    let c = configuracion();
    let Ok(p) = publicacion(
        c.componentes.de(Componente::Ffmpeg),
        Plataforma::Linux,
        "latest".into(),
    ) else {
        panic!("publicación válida");
    };
    let sin = "7b94b223000000000000000000000000000000000000000000000000000000cc  otro.tar.xz\n";
    let dos = format!(
        "{LISTA_FFMPEG}7b94b223000000000000000000000000000000000000000000000000000000ee  ffmpeg-n8.1.1-linux64-gpl-8.1.tar.xz\n"
    );
    for lista in [sin, dos.as_str()] {
        let resultado = elegir(
            c.componentes.de(Componente::Ffmpeg),
            Plataforma::Linux,
            &p,
            lista,
        );
        assert!(
            matches!(resultado, Err(Error::SinPublicacionCompatible { .. })),
            "{resultado:?}"
        );
    }
}

#[test]
fn deno_usa_una_lista_por_archivo() {
    let c = configuracion();
    let Ok(p) = publicacion(
        c.componentes.de(Componente::Deno),
        Plataforma::Linux,
        "v2.9.8".into(),
    ) else {
        panic!("publicación válida");
    };
    assert_eq!(
        p.url_lista_huellas.como_texto(),
        "https://github.com/denoland/deno/releases/download/v2.9.8/deno-x86_64-unknown-linux-gnu.zip.sha256sum"
    );
    let Ok(e) = elegir(
        c.componentes.de(Componente::Deno),
        Plataforma::Linux,
        &p,
        "x",
    ) else {
        panic!("el patrón literal no necesita la lista");
    };
    assert_eq!(e.archivo, "deno-x86_64-unknown-linux-gnu.zip");
}

#[test]
fn la_lista_por_archivo_exige_un_patron_sin_comodin() {
    let c = configuracion();
    let mut deno = c.componentes.de(Componente::Deno).clone();
    let Ok(patron) = PatronArchivo::try_from("deno-*.zip".to_string()) else {
        panic!("patrón válido");
    };
    deno.archivo_linux = patron;
    assert!(publicacion(&deno, Plataforma::Linux, "v2.9.8".into()).is_err());
}

#[test]
fn un_nombre_de_archivo_con_simbolos_de_direccion_se_rechaza() {
    let c = configuracion();
    let Ok(p) = publicacion(
        c.componentes.de(Componente::Ffmpeg),
        Plataforma::Linux,
        "latest".into(),
    ) else {
        panic!("publicación válida");
    };
    let lista = "7b94b223000000000000000000000000000000000000000000000000000000cc  ffmpeg-n8.1?-linux64-gpl-8.1.tar.xz\n";
    assert!(elegir(
        c.componentes.de(Componente::Ffmpeg),
        Plataforma::Linux,
        &p,
        lista
    )
    .is_err());
}
