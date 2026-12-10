//! Extracción segura de binarios desde archivos ZIP y tar.xz.
//!
//! Seguridad frente a recorrido de rutas: nunca se usa la ruta de una
//! entrada para decidir dónde escribir. De cada entrada solo se mira el
//! último componente de su nombre; si coincide con un binario esperado, su
//! contenido se copia a `carpeta_destino.join(nombre_instalado)`, un nombre
//! fijo decidido por [`crate::plataforma`]. Tampoco se crean enlaces: el
//! contenido se copia a un archivo normal.
//!
//! Seguridad frente a bombas de descompresión: cada binario se copia con un
//! tope de bytes (`megabytes_maximos_por_binario` de `celtdv.toml`); si lo
//! pasa, se borra lo escrito y se devuelve
//! [`Error::BinarioDemasiadoGrande`]. El tar.xz se descomprime en memoria
//! hacia el lector del tar, sin tar intermedio en disco.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read};
use std::path::{Path, PathBuf};
use std::thread;

use crate::errores::{Error, Resultado};
use crate::plataforma::BinarioEsperado;

/// Busca el binario esperado cuyo nombre en el paquete coincide con el
/// último componente de `ruta_entrada`.
///
/// Lógica pura: no toca el disco.
pub fn binario_para_entrada<'a>(
    ruta_entrada: &Path,
    esperados: &'a [BinarioEsperado],
) -> Option<&'a BinarioEsperado> {
    let nombre = ruta_entrada.file_name()?;
    esperados
        .iter()
        .find(|b| nombre == OsStr::new(b.nombre_en_paquete))
}

/// Registro de qué binarios se han extraído ya, para quedarse con la
/// primera aparición y detectar los que faltan.
struct Extraidos<'a> {
    esperados: &'a [BinarioEsperado],
    hechos: HashSet<&'static str>,
}

impl<'a> Extraidos<'a> {
    fn nuevo(esperados: &'a [BinarioEsperado]) -> Self {
        Self {
            esperados,
            hechos: HashSet::new(),
        }
    }

    /// Devuelve el binario a extraer para esta entrada, si hace falta.
    fn pendiente(&self, ruta_entrada: &Path) -> Option<&'a BinarioEsperado> {
        binario_para_entrada(ruta_entrada, self.esperados)
            .filter(|b| !self.hechos.contains(b.nombre_instalado))
    }

    fn marcar(&mut self, binario: &BinarioEsperado) {
        self.hechos.insert(binario.nombre_instalado);
    }

    fn completos(&self) -> bool {
        self.hechos.len() == self.esperados.len()
    }

    /// Comprueba que no falta ninguno.
    fn exigir_todos(&self, paquete: &Path) -> Resultado<()> {
        match self
            .esperados
            .iter()
            .find(|b| !self.hechos.contains(b.nombre_instalado))
        {
            Some(falta) => Err(Error::BinarioAusente {
                paquete: paquete.to_path_buf(),
                binario: falta.nombre_en_paquete.to_string(),
            }),
            None => Ok(()),
        }
    }
}

/// Ruta en la que se escribe un binario: `carpeta_destino` unida al nombre
/// fijo seguido de `sufijo` (vacío o el sufijo de los binarios nuevos).
pub fn ruta_destino(carpeta_destino: &Path, binario: &BinarioEsperado, sufijo: &str) -> PathBuf {
    carpeta_destino.join(format!("{}{sufijo}", binario.nombre_instalado))
}

/// Copia el contenido de `origen` a [`ruta_destino`], como mucho
/// `bytes_maximos` bytes.
///
/// # Errores
/// [`Error::Disco`] y [`Error::BinarioDemasiadoGrande`] si el contenido
/// pasa del tope; en ese caso el archivo escrito se borra.
fn copiar_a_destino(
    origen: &mut dyn Read,
    carpeta_destino: &Path,
    binario: &BinarioEsperado,
    sufijo: &str,
    bytes_maximos: u64,
) -> Resultado<PathBuf> {
    let destino = ruta_destino(carpeta_destino, binario, sufijo);
    let error_disco = |origen: io::Error| Error::Disco {
        ruta: destino.clone(),
        origen,
    };
    let archivo = File::create(&destino).map_err(error_disco)?;
    let mut escritor = BufWriter::new(archivo);
    // Uno más que el tope, para distinguir «justo el tope» de «se pasa».
    let mut acotado = origen.take(bytes_maximos.saturating_add(1));
    let copiados = io::copy(&mut acotado, &mut escritor).map_err(error_disco)?;
    io::Write::flush(&mut escritor).map_err(error_disco)?;
    if copiados > bytes_maximos {
        drop(escritor);
        let _ = fs::remove_file(&destino);
        return Err(Error::BinarioDemasiadoGrande {
            ruta: destino,
            bytes_maximos,
        });
    }
    Ok(destino)
}

/// Firma común de [`extraer_de_zip`] y [`extraer_de_tar_xz`]: paquete,
/// carpeta de destino, binarios esperados, sufijo y bytes máximos por
/// binario.
pub type Extractor = fn(&Path, &Path, &[BinarioEsperado], &str, u64) -> Resultado<Vec<PathBuf>>;

/// Extrae de un ZIP los binarios esperados.
///
/// # Parámetros
/// - `ruta_zip`: archivo ZIP ya verificado por huella.
/// - `carpeta_destino`: carpeta de binarios.
/// - `esperados`: binarios a extraer, con su nombre fijo.
/// - `sufijo`: se añade al nombre fijo (para escribir junto al binario en
///   uso sin sustituirlo todavía).
/// - `bytes_maximos`: tope de cada binario descomprimido.
///
/// # Devuelve
/// Las rutas escritas.
///
/// # Errores
/// [`Error::ArchivoComprimido`] si el ZIP está dañado, [`Error::Disco`] al
/// escribir, [`Error::BinarioDemasiadoGrande`] y [`Error::BinarioAusente`]
/// si falta alguno.
pub fn extraer_de_zip(
    ruta_zip: &Path,
    carpeta_destino: &Path,
    esperados: &[BinarioEsperado],
    sufijo: &str,
    bytes_maximos: u64,
) -> Resultado<Vec<PathBuf>> {
    let error_zip = |e: zip::result::ZipError| Error::ArchivoComprimido {
        ruta: ruta_zip.to_path_buf(),
        detalle: e.to_string(),
    };
    let archivo = File::open(ruta_zip).map_err(|origen| Error::Disco {
        ruta: ruta_zip.to_path_buf(),
        origen,
    })?;
    let mut zip = zip::ZipArchive::new(BufReader::new(archivo)).map_err(error_zip)?;
    let mut extraidos = Extraidos::nuevo(esperados);
    let mut escritos = Vec::new();

    for indice in 0..zip.len() {
        if extraidos.completos() {
            break;
        }
        let mut entrada = zip.by_index(indice).map_err(error_zip)?;
        if !entrada.is_file() {
            continue;
        }
        // Solo se usa el último componente del nombre para elegir el nombre
        // fijo; la ruta interna nunca decide dónde se escribe.
        let ruta_entrada = PathBuf::from(entrada.name().map_err(error_zip)?.as_ref());
        let Some(binario) = extraidos.pendiente(&ruta_entrada) else {
            continue;
        };
        escritos.push(copiar_a_destino(
            &mut entrada,
            carpeta_destino,
            binario,
            sufijo,
            bytes_maximos,
        )?);
        extraidos.marcar(binario);
    }
    extraidos.exigir_todos(ruta_zip)?;
    Ok(escritos)
}

/// Extrae de un archivo tar (sin comprimir) los binarios esperados.
///
/// Solo se consideran las entradas de tipo archivo normal; los enlaces y
/// los dispositivos se ignoran.
///
/// # Errores
/// [`Error::ArchivoComprimido`], [`Error::Disco`],
/// [`Error::BinarioDemasiadoGrande`] o [`Error::BinarioAusente`].
pub fn extraer_de_tar(
    ruta_tar: &Path,
    carpeta_destino: &Path,
    esperados: &[BinarioEsperado],
    sufijo: &str,
    bytes_maximos: u64,
) -> Resultado<Vec<PathBuf>> {
    let archivo = File::open(ruta_tar).map_err(|origen| Error::Disco {
        ruta: ruta_tar.to_path_buf(),
        origen,
    })?;
    let destino = Destino {
        carpeta: carpeta_destino,
        esperados,
        sufijo,
        bytes_maximos,
    };
    extraer_de_lector_tar(BufReader::new(archivo), ruta_tar, &destino)
}

/// Extrae de un tar.xz los binarios esperados. Un hilo descomprime el xz
/// hacia una tubería de la que lee el tar: no queda tar intermedio en disco.
///
/// # Errores
/// Los de [`extraer_de_tar`]; si el xz está dañado,
/// [`Error::ArchivoComprimido`] con el detalle del xz.
pub fn extraer_de_tar_xz(
    ruta_xz: &Path,
    carpeta_destino: &Path,
    esperados: &[BinarioEsperado],
    sufijo: &str,
    bytes_maximos: u64,
) -> Resultado<Vec<PathBuf>> {
    let error_disco = |origen: io::Error| Error::Disco {
        ruta: ruta_xz.to_path_buf(),
        origen,
    };
    let entrada = File::open(ruta_xz).map_err(error_disco)?;
    let (lector, escritor) = io::pipe().map_err(error_disco)?;
    let descompresor = thread::spawn(move || {
        let mut escritor = escritor;
        lzma_rs::xz_decompress(&mut BufReader::new(entrada), &mut escritor)
            .map_err(|e| e.to_string())
    });
    let destino = Destino {
        carpeta: carpeta_destino,
        esperados,
        sufijo,
        bytes_maximos,
    };
    // Al soltar el lector, el descompresor deja de escribir aunque el tar
    // no se haya leído entero.
    let del_tar = extraer_de_lector_tar(lector, ruta_xz, &destino);
    let descompresion = descompresor
        .join()
        .unwrap_or_else(|panico| std::panic::resume_unwind(panico));
    match (del_tar, descompresion) {
        (Ok(escritos), _) => Ok(escritos),
        (Err(Error::ArchivoComprimido { .. } | Error::BinarioAusente { .. }), Err(detalle)) => {
            Err(Error::ArchivoComprimido {
                ruta: ruta_xz.to_path_buf(),
                detalle,
            })
        }
        (Err(error), _) => Err(error),
    }
}

/// Dónde y cómo se escriben los binarios extraídos.
struct Destino<'a> {
    carpeta: &'a Path,
    esperados: &'a [BinarioEsperado],
    sufijo: &'a str,
    bytes_maximos: u64,
}

/// Extrae los binarios esperados de un tar que se lee de `lector`;
/// `paquete` es el archivo de origen, para los errores.
fn extraer_de_lector_tar(
    lector: impl Read,
    paquete: &Path,
    destino: &Destino<'_>,
) -> Resultado<Vec<PathBuf>> {
    let error_tar = |e: io::Error| Error::ArchivoComprimido {
        ruta: paquete.to_path_buf(),
        detalle: e.to_string(),
    };
    let mut tar = tar::Archive::new(lector);
    let mut extraidos = Extraidos::nuevo(destino.esperados);
    let mut escritos = Vec::new();

    for entrada in tar.entries().map_err(error_tar)? {
        if extraidos.completos() {
            break;
        }
        let mut entrada = entrada.map_err(error_tar)?;
        if !entrada.header().entry_type().is_file() {
            continue;
        }
        let ruta_entrada = entrada.path().map_err(error_tar)?.into_owned();
        let Some(binario) = extraidos.pendiente(&ruta_entrada) else {
            continue;
        };
        escritos.push(copiar_a_destino(
            &mut entrada,
            destino.carpeta,
            binario,
            destino.sufijo,
            destino.bytes_maximos,
        )?);
        extraidos.marcar(binario);
    }
    extraidos.exigir_todos(paquete)?;
    Ok(escritos)
}

#[cfg(test)]
mod pruebas;
