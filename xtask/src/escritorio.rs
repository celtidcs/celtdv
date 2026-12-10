//! Integración con el escritorio de Linux: la entrada `.desktop` y el
//! icono PNG que lleva el paquete de Linux.
//!
//! En Wayland, el escritorio busca el icono de una ventana en la entrada
//! `.desktop` cuyo nombre es el app_id de la ventana, y en X11 la asocia
//! por `StartupWMClass` (especificación de las entradas de escritorio,
//! https://specifications.freedesktop.org/desktop-entry-spec/latest/). El
//! app_id es [`ID_DE_LA_APLICACION`]. El icono se nombra igual y se dibuja
//! con el mismo código que el de la ventana.

use std::fs;
use std::io::Write;
use std::path::Path;

use celtdv::icono;
use celtdv::ui::ID_DE_LA_APLICACION;
use flate2::write::ZlibEncoder;
use flate2::{Compression, Crc};

use crate::Resultado;

/// Lado del icono PNG, en píxeles: el mismo que el de la ventana.
pub const LADO_DEL_ICONO: u32 = icono::LADO_VENTANA;

/// Firma de todo archivo PNG (https://www.w3.org/TR/png/#5PNG-file-signature).
const FIRMA_PNG: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

/// Profundidad de 8 bits por canal y color RGBA (tipo 6) de la cabecera
/// IHDR (https://www.w3.org/TR/png/#11IHDR).
const BITS_POR_CANAL: u8 = 8;
const COLOR_RGBA: u8 = 6;

/// Bytes por píxel RGBA de 8 bits, los mismos que da el dibujo del icono.
const BYTES_POR_PIXEL: usize = icono::BYTES_POR_PIXEL;

/// Filtro «ninguno» al principio de cada fila (https://www.w3.org/TR/png/#9Filter-types).
const FILTRO_NINGUNO: u8 = 0;

/// Nombre de la entrada de escritorio.
pub fn nombre_de_la_entrada() -> String {
    format!("{ID_DE_LA_APLICACION}.desktop")
}

/// Nombre del icono.
pub fn nombre_del_icono() -> String {
    format!("{ID_DE_LA_APLICACION}.png")
}

/// Texto de la entrada de escritorio. `Exec` lleva el nombre del
/// ejecutable: al instalarla, se cambia por su ruta completa
/// (documentation/usage.md lo explica).
pub fn entrada() -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={nombre}\n\
         Comment={comentario}\n\
         Exec={ejecutable}\n\
         Icon={ID_DE_LA_APLICACION}\n\
         Terminal=false\n\
         Categories=AudioVideo;Network;\n\
         StartupWMClass={ID_DE_LA_APLICACION}\n",
        nombre = celtdv::textos::TITULO,
        comentario = celtdv::textos::SUBTITULO,
        ejecutable = crate::empaquetar::NOMBRE,
    )
}

/// El icono de la ventana en PNG RGBA de [`LADO_DEL_ICONO`] píxeles.
///
/// # Errores
/// Si la compresión falla.
pub fn icono_png() -> Resultado<Vec<u8>> {
    let lado = LADO_DEL_ICONO;
    let pixeles = icono::rgba(lado);
    let bytes_por_fila = lado as usize * BYTES_POR_PIXEL;
    let mut filas = Vec::with_capacity(pixeles.len() + lado as usize);
    for fila in pixeles.chunks(bytes_por_fila) {
        filas.push(FILTRO_NINGUNO);
        filas.extend_from_slice(fila);
    }
    let mut compresor = ZlibEncoder::new(Vec::new(), Compression::best());
    compresor
        .write_all(&filas)
        .map_err(|e| format!("icono PNG: {e}"))?;
    let comprimido = compresor.finish().map_err(|e| format!("icono PNG: {e}"))?;

    let mut cabecera = Vec::new();
    cabecera.extend_from_slice(&lado.to_be_bytes());
    cabecera.extend_from_slice(&lado.to_be_bytes());
    // Profundidad, color, compresión 0, filtro 0 y sin entrelazado.
    cabecera.extend_from_slice(&[BITS_POR_CANAL, COLOR_RGBA, 0, 0, 0]);

    let mut png = FIRMA_PNG.to_vec();
    trozo(&mut png, b"IHDR", &cabecera);
    trozo(&mut png, b"IDAT", &comprimido);
    trozo(&mut png, b"IEND", &[]);
    Ok(png)
}

/// Añade un trozo PNG: longitud, tipo, datos y CRC-32 del tipo y los datos
/// (https://www.w3.org/TR/png/#5Chunk-layout).
fn trozo(png: &mut Vec<u8>, tipo: &[u8; 4], datos: &[u8]) {
    let longitud = u32::try_from(datos.len()).unwrap_or(u32::MAX);
    png.extend_from_slice(&longitud.to_be_bytes());
    png.extend_from_slice(tipo);
    png.extend_from_slice(datos);
    let mut crc = Crc::new();
    crc.update(tipo);
    crc.update(datos);
    png.extend_from_slice(&crc.sum().to_be_bytes());
}

/// Escribe la entrada y el icono en `carpeta`.
///
/// # Errores
/// Si no se pueden escribir.
pub fn escribir(carpeta: &Path) -> Resultado<()> {
    let entrada_ruta = carpeta.join(nombre_de_la_entrada());
    fs::write(&entrada_ruta, entrada()).map_err(|e| format!("{}: {e}", entrada_ruta.display()))?;
    let icono_ruta = carpeta.join(nombre_del_icono());
    fs::write(&icono_ruta, icono_png()?).map_err(|e| format!("{}: {e}", icono_ruta.display()))?;
    println!(
        "escritorio: {} y {}",
        nombre_de_la_entrada(),
        nombre_del_icono()
    );
    Ok(())
}

/// Comprueba que `carpeta` tiene la entrada y el icono, idénticos a los
/// que genera este módulo.
///
/// # Errores
/// Si falta alguno o no coincide.
pub fn comprobar(carpeta: &Path) -> Resultado<()> {
    let entrada_ruta = carpeta.join(nombre_de_la_entrada());
    let leida = fs::read_to_string(&entrada_ruta)
        .map_err(|e| format!("{}: {e}", entrada_ruta.display()))?;
    if leida != entrada() {
        return Err(format!("{} no es la esperada", entrada_ruta.display()).into());
    }
    let icono_ruta = carpeta.join(nombre_del_icono());
    let leido = fs::read(&icono_ruta).map_err(|e| format!("{}: {e}", icono_ruta.display()))?;
    if leido != icono_png()? {
        return Err(format!("{} no es el esperado", icono_ruta.display()).into());
    }
    println!(
        "escritorio: {} y {} correctos",
        nombre_de_la_entrada(),
        nombre_del_icono()
    );
    Ok(())
}

#[cfg(test)]
mod pruebas;
