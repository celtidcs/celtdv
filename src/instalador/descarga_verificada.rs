//! Descargas con tope de tamaño o con su huella comprobada.

use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

use crate::config::{HuellaSha256, UrlHttps};
use crate::errores::{Error, Resultado};

use super::archivos::{borrar_si_existe, tras_limpiar};
use super::descarga::FuenteDePaquetes;
use super::huella::{self, EscritorConHuella};

/// Bytes máximos de una lista de huellas o de su firma. La mayor de las
/// tres, la de yt-dlp, ocupa 1,6 KB y su firma 566 bytes (publicación
/// 2026.12.06); 1 MiB deja margen y no deja que una respuesta anómala llene
/// la memoria.
pub(super) const BYTES_MAXIMOS_DE_LISTA: usize = 1024 * 1024;

/// Descarga un archivo pequeño (una lista de huellas o su firma) en
/// memoria, como mucho [`BYTES_MAXIMOS_DE_LISTA`].
pub(super) fn descargar_pequeno(
    fuente: &dyn FuenteDePaquetes,
    url: &UrlHttps,
) -> Resultado<Vec<u8>> {
    let mut destino = EscritorAcotado {
        bytes: Vec::new(),
        maximo: BYTES_MAXIMOS_DE_LISTA,
    };
    fuente.descargar_pequeno(url, &mut destino)?;
    Ok(destino.bytes)
}

/// Escritor en memoria que falla al pasar de `maximo` bytes.
struct EscritorAcotado {
    bytes: Vec<u8>,
    maximo: usize,
}

impl io::Write for EscritorAcotado {
    fn write(&mut self, datos: &[u8]) -> io::Result<usize> {
        if self.bytes.len().saturating_add(datos.len()) > self.maximo {
            return Err(io::Error::other("la lista supera el tamaño máximo"));
        }
        self.bytes.extend_from_slice(datos);
        Ok(datos.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Descarga `url` en `ruta_destino` y comprueba su huella.
///
/// Si la huella no coincide, o la descarga falla a medias, el archivo se
/// borra antes de devolver el error.
///
/// # Errores
/// Los de la fuente, [`Error::Disco`] y [`Error::HuellaNoCoincide`].
pub fn descargar_y_verificar(
    fuente: &dyn FuenteDePaquetes,
    url: &UrlHttps,
    huella_esperada: &HuellaSha256,
    ruta_destino: &Path,
    progreso: &mut dyn FnMut(u64, Option<u64>),
) -> Resultado<()> {
    let resultado =
        descargar_con_huella(fuente, url, ruta_destino, progreso).and_then(|obtenida| {
            if huella::coincide(huella_esperada, &obtenida) {
                Ok(())
            } else {
                Err(Error::HuellaNoCoincide {
                    archivo: ruta_destino.to_path_buf(),
                    esperada: huella_esperada.como_texto().to_string(),
                    obtenida,
                })
            }
        });
    if resultado.is_err() {
        // El error de la descarga o de la huella manda sobre el del borrado.
        return tras_limpiar(resultado, borrar_si_existe(ruta_destino), |()| {});
    }
    resultado
}

/// Descarga a disco calculando la huella al vuelo.
fn descargar_con_huella(
    fuente: &dyn FuenteDePaquetes,
    url: &UrlHttps,
    ruta_destino: &Path,
    progreso: &mut dyn FnMut(u64, Option<u64>),
) -> Resultado<String> {
    let error_disco = |origen: io::Error| Error::Disco {
        ruta: ruta_destino.to_path_buf(),
        origen,
    };
    let archivo = File::create(ruta_destino).map_err(error_disco)?;
    let mut escritor = EscritorConHuella::nuevo(BufWriter::new(archivo));
    fuente.descargar(url, &mut escritor, progreso)?;
    escritor.terminar().map_err(error_disco)
}

// Sus pruebas quitan el permiso de escritura con los modos de Unix.
#[cfg(all(test, unix))]
#[path = "descarga_verificada/pruebas.rs"]
mod pruebas;
