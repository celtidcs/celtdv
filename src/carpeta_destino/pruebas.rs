//! Pruebas de la validación de la carpeta de destino.

use super::*;

fn motivo(texto: &str) -> Option<MotivoCarpeta> {
    match CarpetaDestino::nueva(texto) {
        Err(Error::CarpetaDestinoNoValida { motivo, .. }) => Some(motivo),
        _ => None,
    }
}

#[test]
fn vacia_no_vale() {
    assert_eq!(motivo(""), Some(MotivoCarpeta::Vacia));
    assert_eq!(motivo("   "), Some(MotivoCarpeta::Vacia));
}

#[test]
fn relativa_no_vale() {
    assert_eq!(motivo("descargas"), Some(MotivoCarpeta::Relativa));
    assert_eq!(motivo("./videos"), Some(MotivoCarpeta::Relativa));
}

#[test]
fn inexistente_no_vale() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let falta = temporal.path().join("no-existe");
    assert_eq!(
        motivo(&falta.to_string_lossy()),
        Some(MotivoCarpeta::NoExiste)
    );
}

#[test]
fn un_archivo_no_es_una_carpeta() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let archivo = temporal.path().join("a.txt");
    fs::write(&archivo, "x").expect("archivo");
    assert_eq!(
        motivo(&archivo.to_string_lossy()),
        Some(MotivoCarpeta::NoEsCarpeta)
    );
}

#[test]
fn una_carpeta_valida_se_acepta_y_no_deja_rastro() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let texto = format!("  {}  ", temporal.path().display());
    let carpeta = CarpetaDestino::nueva(&texto).expect("carpeta válida");
    assert_eq!(carpeta.ruta(), temporal.path());
    let restos = fs::read_dir(temporal.path()).expect("leer").count();
    assert_eq!(restos, 0, "la prueba de escritura se borra");
}

#[test]
fn una_carpeta_con_aspecto_de_plantilla_se_acepta_tal_cual() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let rara = temporal.path().join("vídeos %(title)s 100%");
    fs::create_dir_all(&rara).expect("carpeta");
    let carpeta = CarpetaDestino::desde_ruta(&rara).expect("carpeta válida");
    assert_eq!(carpeta.ruta(), rara.as_path());
}

#[cfg(unix)]
#[test]
fn sin_permiso_de_escritura_no_vale() {
    use std::os::unix::fs::PermissionsExt;
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let cerrada = temporal.path().join("cerrada");
    fs::create_dir_all(&cerrada).expect("carpeta");
    fs::set_permissions(&cerrada, fs::Permissions::from_mode(0o555)).expect("permisos");
    let resultado = motivo(&cerrada.to_string_lossy());
    // El superusuario puede escribir igualmente: entonces la prueba no aplica.
    let se_puede_escribir = fs::write(cerrada.join("x"), "x").is_ok();
    fs::set_permissions(&cerrada, fs::Permissions::from_mode(0o755)).expect("permisos");
    if !se_puede_escribir {
        assert!(
            matches!(resultado, Some(MotivoCarpeta::SinEscritura(_))),
            "{resultado:?}"
        );
    }
}

#[test]
fn la_forma_se_decide_sin_tocar_disco() {
    assert_eq!(validar_forma(""), Err(MotivoCarpeta::Vacia));
    assert_eq!(validar_forma("a/b"), Err(MotivoCarpeta::Relativa));
    let absoluta = std::env::temp_dir();
    assert_eq!(
        validar_forma(&absoluta.to_string_lossy()),
        Ok(absoluta.clone())
    );
}
