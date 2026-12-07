//! Pruebas de `empaquetar`.

use super::*;

#[test]
fn los_nombres_del_paquete_llevan_version_y_plataforma() {
    assert_eq!(
        nombre_paquete(Plataforma::Windows),
        format!("celtdv-{VERSION}-windows-x86_64.zip")
    );
    assert_eq!(
        nombre_paquete(Plataforma::Linux),
        format!("celtdv-{VERSION}-linux-x86_64.tar.gz")
    );
    assert_eq!(nombre_ejecutable(Plataforma::Windows), "celtdv.exe");
}

#[test]
fn la_configuracion_del_empaquetado_es_valida() {
    let texto = include_str!("../../empaquetado.toml");
    let empaquetado: Empaquetado = toml::from_str(texto).expect("empaquetado.toml válido");
    assert!(empaquetado.licencias.len() >= 3);
    assert!(empaquetado
        .licencias
        .iter()
        .all(|l| celtdv::config::es_nombre_simple(&l.archivo)));
}

#[test]
fn el_nombre_en_el_paquete_cuelga_de_la_carpeta_raiz() {
    let montaje = Path::new("m");
    let archivo = montaje.join("celtdv-datos").join("bin").join("yt-dlp");
    assert_eq!(
        nombre_en_paquete(montaje, &archivo).ok(),
        Some(format!("celtdv-{VERSION}/celtdv-datos/bin/yt-dlp"))
    );
}

/// La versión se declara una sola vez, en `[workspace.package]` del
/// manifiesto raíz, y el paquete lleva esa. Falla si celtdv o xtask
/// vuelven a declarar una versión propia o si el paquete toma otra.
#[test]
fn la_version_se_declara_solo_en_el_manifiesto_raiz() {
    let leer = |texto: &str| -> toml::Value {
        let Ok(valor) = toml::from_str(texto) else {
            panic!("manifiesto no válido");
        };
        valor
    };
    let raiz = leer(include_str!("../../../Cargo.toml"));
    let xtask = leer(include_str!("../../Cargo.toml"));
    let declarada = raiz
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str);
    assert_eq!(declarada, Some(VERSION));
    for (nombre, manifiesto) in [("celtdv", &raiz), ("xtask", &xtask)] {
        let version = manifiesto.get("package").and_then(|p| p.get("version"));
        let heredada = version
            .and_then(|v| v.get("workspace"))
            .and_then(toml::Value::as_bool);
        assert_eq!(heredada, Some(true), "{nombre} debe heredar la versión");
    }
    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
}
