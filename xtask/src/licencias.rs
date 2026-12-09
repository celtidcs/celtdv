//! Licencias de los componentes que viajan en el paquete.
//!
//! Los textos están en el repositorio, en [`CARPETA_DEL_REPOSITORIO`], y
//! `xtask/empaquetado.toml` fija para cada uno su origen, la dirección
//! oficial de donde se tomó y su huella sha256. El empaquetado no usa la
//! red: copia los textos y comprueba cada huella; `probar-paquete` vuelve a
//! comprobarlas en el paquete extraído.

use std::fs;
use std::path::Path;

use celtdv::config::{es_nombre_simple, HuellaSha256, UrlHttps};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::Resultado;

/// Carpeta del repositorio con los textos de las licencias.
pub const CARPETA_DEL_REPOSITORIO: &str = "recursos/licencias";

/// Separador de las rutas de `origen`, relativas a la raíz del repositorio
/// y escritas igual en Windows y en Linux.
const SEPARADOR_DE_ORIGEN: char = '/';

/// Texto de `xtask/empaquetado.toml`, el mismo para empaquetar y para
/// probar el paquete.
pub const TEXTO_DEL_EMPAQUETADO: &str = include_str!("../empaquetado.toml");

/// Configuración del empaquetado.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empaquetado {
    /// Licencias que viajan en el paquete.
    pub licencias: Vec<Licencia>,
}

/// Una licencia fijada.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Licencia {
    /// Nombre en la carpeta de licencias del paquete.
    pub archivo: String,
    /// Ruta del texto, relativa a la raíz del repositorio y dentro de
    /// [`CARPETA_DEL_REPOSITORIO`].
    pub origen: String,
    /// Dirección oficial de donde se tomó el texto, fijada a un commit o
    /// una etiqueta. Solo es la cita de la fuente: no se descarga.
    pub url_oficial: UrlHttps,
    /// Huella sha256 del texto.
    pub sha256: HuellaSha256,
}

/// Lee y valida `xtask/empaquetado.toml`.
///
/// # Errores
/// Si el TOML no es válido, una huella está mal escrita, un nombre no es
/// simple o un origen no está en [`CARPETA_DEL_REPOSITORIO`].
pub fn leer(texto: &str) -> Resultado<Empaquetado> {
    let empaquetado: Empaquetado =
        toml::from_str(texto).map_err(|e| format!("empaquetado.toml: {e}"))?;
    for licencia in &empaquetado.licencias {
        if !es_nombre_simple(&licencia.archivo) {
            return Err(format!(
                "nombre de licencia no válido: {}",
                licencia.archivo
            ));
        }
        if !origen_valido(&licencia.origen) {
            return Err(format!(
                "el origen de {} tiene que ser un archivo de {CARPETA_DEL_REPOSITORIO}: {}",
                licencia.archivo, licencia.origen
            ));
        }
    }
    Ok(empaquetado)
}

/// `origen` es `recursos/licencias/<nombre simple>`.
fn origen_valido(origen: &str) -> bool {
    origen
        .strip_prefix(CARPETA_DEL_REPOSITORIO)
        .and_then(|resto| resto.strip_prefix(SEPARADOR_DE_ORIGEN))
        .is_some_and(es_nombre_simple)
}

/// Huella sha256 de `bytes` en hexadecimal y minúsculas.
pub fn huella_de(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|octeto| format!("{octeto:02x}"))
        .collect()
}

/// Comprueba que `bytes` tiene la huella fijada de `licencia`.
///
/// # Errores
/// Si no coincide, con las dos huellas.
pub fn comprobar(licencia: &Licencia, bytes: &[u8]) -> Resultado<()> {
    let calculada = huella_de(bytes);
    if calculada == licencia.sha256.como_texto() {
        return Ok(());
    }
    Err(format!(
        "la licencia {} no coincide con su huella fijada: esperada {}, calculada {calculada}",
        licencia.archivo,
        licencia.sha256.como_texto()
    ))
}

/// Copia a `destino` las licencias del repositorio `raiz`, comprobando la
/// huella de cada una antes de escribirla. No usa la red.
///
/// # Errores
/// Si un texto falta, no coincide con su huella o no se puede escribir.
pub fn copiar(raiz: &Path, empaquetado: &Empaquetado, destino: &Path) -> Resultado<()> {
    fs::create_dir_all(destino).map_err(|e| format!("{}: {e}", destino.display()))?;
    for licencia in &empaquetado.licencias {
        let origen = raiz.join(&licencia.origen);
        let bytes = fs::read(&origen).map_err(|e| format!("{}: {e}", origen.display()))?;
        comprobar(licencia, &bytes)?;
        let ruta_final = destino.join(&licencia.archivo);
        fs::write(&ruta_final, &bytes).map_err(|e| format!("{}: {e}", ruta_final.display()))?;
        println!(
            "licencia: {} ({})",
            licencia.archivo,
            licencia.url_oficial.como_texto()
        );
    }
    Ok(())
}

/// Comprueba que la carpeta de licencias de un paquete tiene exactamente
/// las licencias fijadas, cada una con su huella.
///
/// # Errores
/// Si falta o sobra un archivo o alguno no coincide con su huella.
pub fn comprobar_carpeta(empaquetado: &Empaquetado, carpeta: &Path) -> Resultado<()> {
    let mut encontrados: Vec<String> = fs::read_dir(carpeta)
        .map_err(|e| format!("{}: {e}", carpeta.display()))?
        .filter_map(Result::ok)
        .map(|entrada| entrada.file_name().to_string_lossy().into_owned())
        .collect();
    encontrados.sort();
    let mut esperados: Vec<String> = empaquetado
        .licencias
        .iter()
        .map(|l| l.archivo.clone())
        .collect();
    esperados.sort();
    if encontrados != esperados {
        return Err(format!(
            "las licencias del paquete no son las fijadas: hay {encontrados:?}, se esperan {esperados:?}"
        ));
    }
    for licencia in &empaquetado.licencias {
        let ruta = carpeta.join(&licencia.archivo);
        let bytes = fs::read(&ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
        comprobar(licencia, &bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas;
