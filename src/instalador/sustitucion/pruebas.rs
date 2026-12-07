//! Pruebas de la sustitución transaccional con un disco simulado.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use super::*;

/// Disco en memoria: ruta → contenido. Falla una sola vez al renombrar
/// hacia `destino_que_falla`: es el paso que falla; la recuperación
/// posterior hacia esa ruta sí funciona.
struct DiscoSimulado {
    archivos: RefCell<BTreeMap<PathBuf, &'static str>>,
    destino_que_falla: Option<PathBuf>,
    ya_fallo: Cell<bool>,
}

impl DiscoSimulado {
    fn nuevo(archivos: &[(&str, &'static str)], destino_que_falla: Option<&str>) -> Self {
        Self {
            archivos: RefCell::new(
                archivos
                    .iter()
                    .map(|(ruta, contenido)| (PathBuf::from(ruta), *contenido))
                    .collect(),
            ),
            destino_que_falla: destino_que_falla.map(PathBuf::from),
            ya_fallo: Cell::new(false),
        }
    }

    fn contenido(&self) -> BTreeMap<PathBuf, &'static str> {
        self.archivos.borrow().clone()
    }
}

impl SistemaDeArchivos for DiscoSimulado {
    fn renombrar(&self, de: &Path, a: &Path) -> io::Result<()> {
        if self.destino_que_falla.as_deref() == Some(a) && !self.ya_fallo.replace(true) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "simulado"));
        }
        let mut archivos = self.archivos.borrow_mut();
        let contenido = archivos
            .remove(de)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        archivos.insert(a.to_path_buf(), contenido);
        Ok(())
    }

    fn existe(&self, ruta: &Path) -> bool {
        self.archivos.borrow().contains_key(ruta)
    }

    fn borrar(&self, ruta: &Path) -> io::Result<()> {
        self.archivos
            .borrow_mut()
            .remove(ruta)
            .map(|_| ())
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
}

fn pares_ffmpeg() -> Vec<ParNuevo> {
    ["ffmpeg", "ffprobe"]
        .iter()
        .map(|b| ParNuevo {
            nuevo: PathBuf::from(format!("bin/{b}.nuevo")),
            definitivo: PathBuf::from(format!("bin/{b}")),
        })
        .collect()
}

const INSTALADOS: [(&str, &str); 4] = [
    ("bin/ffmpeg", "ffmpeg viejo"),
    ("bin/ffprobe", "ffprobe viejo"),
    ("bin/ffmpeg.nuevo", "ffmpeg nuevo"),
    ("bin/ffprobe.nuevo", "ffprobe nuevo"),
];

#[test]
fn sustituye_todos_y_borra_los_apartados() {
    let disco = DiscoSimulado::nuevo(&INSTALADOS, None);
    assert!(sustituir(&disco, &pares_ffmpeg()).is_ok());
    let esperado: BTreeMap<PathBuf, &str> = [
        (PathBuf::from("bin/ffmpeg"), "ffmpeg nuevo"),
        (PathBuf::from("bin/ffprobe"), "ffprobe nuevo"),
    ]
    .into_iter()
    .collect();
    assert_eq!(disco.contenido(), esperado);
}

#[test]
fn si_falla_el_segundo_se_restaura_el_primero() {
    let disco = DiscoSimulado::nuevo(&INSTALADOS, Some("bin/ffprobe"));
    let resultado = sustituir(&disco, &pares_ffmpeg());
    assert!(
        matches!(&resultado, Err(Error::Disco { ruta, .. }) if ruta == Path::new("bin/ffprobe")),
        "{resultado:?}"
    );
    // Todo como estaba: los anteriores en su sitio y los nuevos con su
    // sufijo, sin apartados.
    let esperado: BTreeMap<PathBuf, &str> = INSTALADOS
        .iter()
        .map(|(r, c)| (PathBuf::from(r), *c))
        .collect();
    assert_eq!(disco.contenido(), esperado);
}

#[test]
fn si_falla_al_apartar_el_segundo_se_restaura_el_primero() {
    let disco = DiscoSimulado::nuevo(&INSTALADOS, Some("bin/ffprobe.anterior"));
    assert!(sustituir(&disco, &pares_ffmpeg()).is_err());
    let esperado: BTreeMap<PathBuf, &str> = INSTALADOS
        .iter()
        .map(|(r, c)| (PathBuf::from(r), *c))
        .collect();
    assert_eq!(disco.contenido(), esperado);
}

#[test]
fn primera_instalacion_sin_anteriores() {
    let disco = DiscoSimulado::nuevo(&INSTALADOS[2..], None);
    assert!(sustituir(&disco, &pares_ffmpeg()).is_ok());
    assert_eq!(disco.contenido().len(), 2);
    assert!(disco.existe(Path::new("bin/ffprobe")));
}

#[test]
fn la_ruta_apartada_lleva_el_sufijo() {
    assert_eq!(
        ruta_anterior(Path::new("bin/ffmpeg")),
        PathBuf::from("bin/ffmpeg.anterior")
    );
}
