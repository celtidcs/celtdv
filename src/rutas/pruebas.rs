//! Pruebas de `rutas`.

use super::*;
use crate::config::por_defecto;

fn ejecutable_inyectado() -> PathBuf {
    Path::new("unidad")
        .join("aplicaciones")
        .join("celtdv")
        .join("celtdv.exe")
}

#[test]
fn la_base_es_la_carpeta_del_ejecutable() {
    let exe = ejecutable_inyectado();
    let Ok(base) = carpeta_del_ejecutable(&exe) else {
        panic!("debería tener carpeta padre");
    };
    assert_eq!(
        base,
        Path::new("unidad").join("aplicaciones").join("celtdv")
    );
}

#[test]
fn la_configuracion_esta_junto_al_ejecutable() {
    let exe = ejecutable_inyectado();
    let Ok(ruta) = archivo_configuracion(&exe) else {
        panic!("debería resolverse");
    };
    assert_eq!(
        ruta,
        Path::new("unidad")
            .join("aplicaciones")
            .join("celtdv")
            .join("celtdv.toml")
    );
}

#[test]
fn todas_las_carpetas_cuelgan_de_la_del_ejecutable() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let exe = ejecutable_inyectado();
    let Ok(carpetas) = CarpetasPortables::desde_ejecutable(&exe, &c.carpetas) else {
        panic!("debería resolverse");
    };
    let base = Path::new("unidad").join("aplicaciones").join("celtdv");
    assert_eq!(carpetas.base(), base);
    assert_eq!(carpetas.datos(), base.join("celtdv-datos"));
    assert_eq!(carpetas.binarios(), base.join("celtdv-datos").join("bin"));
    for carpeta in carpetas.todas() {
        assert!(carpeta.starts_with(&base), "{carpeta:?} fuera de {base:?}");
        assert!(carpeta.starts_with(carpetas.datos()));
    }
}

#[test]
fn el_binario_de_yt_dlp_es_ruta_absoluta_en_bin() {
    let Ok(c) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let base = std::env::temp_dir().join("portable");
    let carpetas = CarpetasPortables::desde_base(&base, &c.carpetas);
    let ytdlp = carpetas.binario(Plataforma::Linux, Componente::YtDlp);
    assert!(ytdlp.is_absolute());
    assert_eq!(ytdlp, carpetas.binarios().join("yt-dlp"));
}

#[test]
fn ruta_sin_carpeta_padre_es_error() {
    assert!(carpeta_del_ejecutable(Path::new("celtdv")).is_err());
}
