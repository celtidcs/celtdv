//! Carpeta de destino de las descargas, validada en la frontera.
//!
//! Lo que escribe el usuario solo se acepta si es una ruta absoluta de una
//! carpeta que existe y en la que se puede escribir. La forma (vacía o
//! relativa) se decide sin tocar disco ([`validar_forma`]); la existencia y
//! la escritura se comprueban en [`CarpetaDestino::nueva`].

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use crate::errores::{Error, MotivoCarpeta, Resultado};

/// Nombre del archivo con el que se prueba que se puede escribir. Lleva el
/// identificador del proceso para no chocar con otro CeltDV.
const PREFIJO_PRUEBA_ESCRITURA: &str = ".celtdv-prueba-de-escritura-";

/// Carpeta de destino validada.
///
/// Invariante: la ruta es absoluta y, al crearla, existía, era una carpeta
/// y se podía escribir en ella.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarpetaDestino(PathBuf);

impl CarpetaDestino {
    /// Valida lo que escribió el usuario (se recortan los espacios de los
    /// extremos).
    ///
    /// # Errores
    /// [`Error::CarpetaDestinoNoValida`] con el motivo.
    pub fn nueva(texto: &str) -> Resultado<Self> {
        let recortado = texto.trim();
        let error = |motivo| Error::CarpetaDestinoNoValida {
            ruta: recortado.to_string(),
            motivo,
        };
        let ruta = validar_forma(recortado).map_err(error)?;
        comprobar_en_disco(&ruta).map_err(error)?;
        Ok(Self(ruta))
    }

    /// Valida una ruta.
    ///
    /// # Errores
    /// Los de [`CarpetaDestino::nueva`].
    pub fn desde_ruta(ruta: &Path) -> Resultado<Self> {
        Self::nueva(&ruta.to_string_lossy())
    }

    /// La ruta absoluta de la carpeta.
    pub fn ruta(&self) -> &Path {
        &self.0
    }

    /// Solo para las pruebas de módulos de lógica pura que no deben tocar
    /// disco.
    #[cfg(test)]
    pub(crate) fn sin_comprobar(ruta: PathBuf) -> Self {
        Self(ruta)
    }
}

/// Comprueba la forma de la ruta sin tocar disco: no vacía y absoluta.
///
/// # Errores
/// [`MotivoCarpeta::Vacia`] o [`MotivoCarpeta::Relativa`].
pub fn validar_forma(texto: &str) -> Result<PathBuf, MotivoCarpeta> {
    if texto.is_empty() {
        return Err(MotivoCarpeta::Vacia);
    }
    let ruta = PathBuf::from(texto);
    if !ruta.is_absolute() {
        return Err(MotivoCarpeta::Relativa);
    }
    Ok(ruta)
}

/// Comprueba que la carpeta existe y que se puede escribir en ella,
/// creando y borrando un archivo de prueba.
fn comprobar_en_disco(ruta: &Path) -> Result<(), MotivoCarpeta> {
    let datos = fs::metadata(ruta).map_err(|_| MotivoCarpeta::NoExiste)?;
    if !datos.is_dir() {
        return Err(MotivoCarpeta::NoEsCarpeta);
    }
    let prueba = ruta.join(format!("{PREFIJO_PRUEBA_ESCRITURA}{}", std::process::id()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&prueba)
        .map_err(|e| MotivoCarpeta::SinEscritura(e.to_string()))?;
    fs::remove_file(&prueba).map_err(|e| MotivoCarpeta::SinEscritura(e.to_string()))
}

#[cfg(test)]
mod pruebas;
