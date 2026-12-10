//! Pruebas de `descarga_verificada` (solo en Unix: usan sus permisos).

use super::*;
use crate::config::UrlHttps;

/// Fuente que escribe unos bytes y deja la carpeta del destino sin permiso
/// de escritura, para que el borrado posterior falle.
struct FuenteQueBloqueaLaCarpeta {
    carpeta: std::path::PathBuf,
}

impl crate::instalador::descarga::FuenteDePaquetes for FuenteQueBloqueaLaCarpeta {
    fn descargar(
        &self,
        _url: &UrlHttps,
        destino: &mut dyn std::io::Write,
        _progreso: crate::instalador::descarga::AvisoProgreso<'_>,
    ) -> Resultado<u64> {
        use std::os::unix::fs::PermissionsExt;
        let _ = destino.write_all(b"paquete manipulado");
        let _ = std::fs::set_permissions(&self.carpeta, std::fs::Permissions::from_mode(0o555));
        Ok(18)
    }

    fn redireccion(&self, _url: &UrlHttps) -> Resultado<Option<String>> {
        Ok(None)
    }
}

/// Y5: si la huella no coincide y además no se puede borrar el archivo,
/// el error sigue siendo el de seguridad.
#[test]
fn una_huella_distinta_no_se_esconde_tras_un_fallo_al_borrar() {
    use std::os::unix::fs::PermissionsExt;
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let carpeta = temporal.path().join("tmp");
    assert!(std::fs::create_dir(&carpeta).is_ok());
    let fuente = FuenteQueBloqueaLaCarpeta {
        carpeta: carpeta.clone(),
    };
    let (Ok(url), Ok(huella)) = (
        UrlHttps::try_from("https://ejemplo.org/paquete".to_string()),
        crate::config::HuellaSha256::try_from("0".repeat(64)),
    ) else {
        panic!("datos de prueba");
    };
    let resultado = descargar_y_verificar(
        &fuente,
        &url,
        &huella,
        &carpeta.join("paquete"),
        &mut |_, _| {},
    );
    let _ = std::fs::set_permissions(&carpeta, std::fs::Permissions::from_mode(0o755));
    assert!(
        matches!(resultado, Err(Error::HuellaNoCoincide { .. })),
        "{resultado:?}"
    );
}
