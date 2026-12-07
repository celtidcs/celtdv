//! Extracción segura de binarios desde archivos ZIP y tar.xz.
//!
//! Seguridad frente a recorrido de rutas: nunca se usa la ruta de una
//! entrada para decidir dónde escribir. De cada entrada solo se mira el
//! último componente de su nombre; si coincide con un binario esperado, su
//! contenido se copia a `carpeta_destino.join(nombre_instalado)`, un nombre
//! fijo decidido por [`crate::plataforma`]. Tampoco se crean enlaces: el
//! contenido se copia a un archivo normal.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read};
use std::path::{Path, PathBuf};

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

/// Copia el contenido de `origen` a [`ruta_destino`].
fn copiar_a_destino(
    origen: &mut dyn Read,
    carpeta_destino: &Path,
    binario: &BinarioEsperado,
    sufijo: &str,
) -> Resultado<PathBuf> {
    let destino = ruta_destino(carpeta_destino, binario, sufijo);
    let error_disco = |origen: io::Error| Error::Disco {
        ruta: destino.clone(),
        origen,
    };
    let archivo = File::create(&destino).map_err(error_disco)?;
    let mut escritor = BufWriter::new(archivo);
    io::copy(origen, &mut escritor).map_err(error_disco)?;
    io::Write::flush(&mut escritor).map_err(error_disco)?;
    Ok(destino)
}

/// Extrae de un ZIP los binarios esperados.
///
/// # Parámetros
/// - `ruta_zip`: archivo ZIP ya verificado por huella.
/// - `carpeta_destino`: carpeta de binarios.
/// - `esperados`: binarios a extraer, con su nombre fijo.
/// - `sufijo`: se añade al nombre fijo (para escribir junto al binario en
///   uso sin sustituirlo todavía).
///
/// # Devuelve
/// Las rutas escritas.
///
/// # Errores
/// [`Error::ArchivoComprimido`] si el ZIP está dañado, [`Error::Disco`] al
/// escribir y [`Error::BinarioAusente`] si falta alguno.
pub fn extraer_de_zip(
    ruta_zip: &Path,
    carpeta_destino: &Path,
    esperados: &[BinarioEsperado],
    sufijo: &str,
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
        )?);
        extraidos.marcar(binario);
    }
    extraidos.exigir_todos(ruta_zip)?;
    Ok(escritos)
}

/// Descomprime un archivo `.xz` a `ruta_salida`.
///
/// # Errores
/// [`Error::Disco`] o [`Error::ArchivoComprimido`].
pub fn descomprimir_xz(ruta_xz: &Path, ruta_salida: &Path) -> Resultado<()> {
    let entrada = File::open(ruta_xz).map_err(|origen| Error::Disco {
        ruta: ruta_xz.to_path_buf(),
        origen,
    })?;
    let salida = File::create(ruta_salida).map_err(|origen| Error::Disco {
        ruta: ruta_salida.to_path_buf(),
        origen,
    })?;
    let mut lector = BufReader::new(entrada);
    let mut escritor = BufWriter::new(salida);
    lzma_rs::xz_decompress(&mut lector, &mut escritor).map_err(|e| Error::ArchivoComprimido {
        ruta: ruta_xz.to_path_buf(),
        detalle: e.to_string(),
    })?;
    io::Write::flush(&mut escritor).map_err(|origen| Error::Disco {
        ruta: ruta_salida.to_path_buf(),
        origen,
    })
}

/// Extrae de un archivo tar (sin comprimir) los binarios esperados.
///
/// Solo se consideran las entradas de tipo archivo normal; los enlaces y
/// los dispositivos se ignoran.
///
/// # Errores
/// [`Error::ArchivoComprimido`], [`Error::Disco`] o
/// [`Error::BinarioAusente`].
pub fn extraer_de_tar(
    ruta_tar: &Path,
    carpeta_destino: &Path,
    esperados: &[BinarioEsperado],
    sufijo: &str,
) -> Resultado<Vec<PathBuf>> {
    let error_tar = |e: io::Error| Error::ArchivoComprimido {
        ruta: ruta_tar.to_path_buf(),
        detalle: e.to_string(),
    };
    let archivo = File::open(ruta_tar).map_err(|origen| Error::Disco {
        ruta: ruta_tar.to_path_buf(),
        origen,
    })?;
    let mut tar = tar::Archive::new(BufReader::new(archivo));
    let mut extraidos = Extraidos::nuevo(esperados);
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
            carpeta_destino,
            binario,
            sufijo,
        )?);
        extraidos.marcar(binario);
    }
    extraidos.exigir_todos(ruta_tar)?;
    Ok(escritos)
}

#[cfg(test)]
mod pruebas;
