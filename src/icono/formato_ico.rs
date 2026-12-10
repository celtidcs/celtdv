//! Formato del archivo `.ico` de Windows: ICONDIR, ICONDIRENTRY y
//! BITMAPINFOHEADER
//! (<https://learn.microsoft.com/previous-versions/ms997538(v=msdn.10)>).
//!
//! Lógica pura: recibe los píxeles de [`super::rgba`].

use super::{rgba, BYTES_POR_PIXEL, LADOS_ICO};

/// Tamaño de la cabecera BITMAPINFOHEADER.
const TAMANO_CABECERA_BMP: u32 = 40;
/// Tamaño de la cabecera ICONDIR y de cada entrada ICONDIRENTRY.
const TAMANO_DIRECTORIO_ICO: u32 = 6;
const TAMANO_ENTRADA_ICO: u32 = 16;
/// Bits por píxel (BGRA).
const BITS_POR_PIXEL: u16 = 32;
/// Tipo de recurso del ICONDIR: 1 es un icono.
const TIPO_ICONO: u16 = 1;
/// Planos de color de cada imagen: siempre 1.
const PLANOS_DE_COLOR: u16 = 1;
/// Píxeles que cubre cada palabra de la máscara AND (1 bit por píxel, en
/// palabras de 32 bits).
const BITS_POR_FILA_DE_MASCARA: u32 = 32;
/// Bytes de cada palabra de la máscara.
const BYTES_POR_PALABRA: u32 = 4;
/// Bytes de los cuatro campos finales de BITMAPINFOHEADER, a cero
/// (resolución horizontal y vertical, colores usados e importantes).
const BYTES_FINALES_DE_CABECERA: usize = 16;
/// Lado mayor que admite un `.ico` (se escribe como 0 en su entrada).
const LADO_MAXIMO_ICO: u32 = 256;

/// Con lados de como mucho 256 y cuatro imágenes, todas las conversiones
/// de tamaños de este módulo son exactas.
const _: () = {
    let mut i = 0;
    while i < LADOS_ICO.len() {
        assert!(LADOS_ICO[i] > 0 && LADOS_ICO[i] <= LADO_MAXIMO_ICO);
        i += 1;
    }
};

/// Convierte un tamaño que cabe por construcción (ver el aserto de los
/// lados); si no cupiera, se satura en vez de dar la vuelta.
fn en_u32(valor: usize) -> u32 {
    u32::try_from(valor).unwrap_or(u32::MAX)
}

/// Archivo `.ico` con una imagen BMP de 32 bits por cada lado de
/// [`LADOS_ICO`].
pub fn ico() -> Vec<u8> {
    let imagenes: Vec<(u32, Vec<u8>)> = LADOS_ICO.iter().map(|l| (*l, imagen_bmp(*l))).collect();
    let mut salida = Vec::new();
    salida.extend_from_slice(&0u16.to_le_bytes());
    salida.extend_from_slice(&TIPO_ICONO.to_le_bytes());
    let cuantas = u16::try_from(imagenes.len()).unwrap_or(u16::MAX);
    salida.extend_from_slice(&cuantas.to_le_bytes());
    let mut desplazamiento = TAMANO_DIRECTORIO_ICO + TAMANO_ENTRADA_ICO * en_u32(imagenes.len());
    for (lado, datos) in &imagenes {
        // 256 se escribe como 0 en el byte de la anchura y la altura.
        let byte_lado = u8::try_from(*lado).unwrap_or(0);
        salida.extend_from_slice(&[byte_lado, byte_lado, 0, 0]);
        salida.extend_from_slice(&PLANOS_DE_COLOR.to_le_bytes());
        salida.extend_from_slice(&BITS_POR_PIXEL.to_le_bytes());
        salida.extend_from_slice(&en_u32(datos.len()).to_le_bytes());
        salida.extend_from_slice(&desplazamiento.to_le_bytes());
        desplazamiento += en_u32(datos.len());
    }
    for (_, datos) in imagenes {
        salida.extend_from_slice(&datos);
    }
    salida
}

/// Imagen BMP de un `.ico`: cabecera, píxeles BGRA de abajo arriba y la
/// máscara AND (toda a cero: la transparencia va en el alfa).
fn imagen_bmp(lado: u32) -> Vec<u8> {
    let pixeles = rgba(lado);
    let bytes_fila_mascara = lado.div_ceil(BITS_POR_FILA_DE_MASCARA) * BYTES_POR_PALABRA;
    let bytes_por_pixel = en_u32(BYTES_POR_PIXEL);
    let tamano_imagen = lado * lado * bytes_por_pixel + bytes_fila_mascara * lado;
    let lado_con_signo = i32::try_from(lado).unwrap_or(i32::MAX);
    let mut salida = Vec::new();
    salida.extend_from_slice(&TAMANO_CABECERA_BMP.to_le_bytes());
    salida.extend_from_slice(&lado_con_signo.to_le_bytes());
    // La altura cuenta la imagen y la máscara.
    salida.extend_from_slice(&lado_con_signo.saturating_mul(2).to_le_bytes());
    salida.extend_from_slice(&PLANOS_DE_COLOR.to_le_bytes());
    salida.extend_from_slice(&BITS_POR_PIXEL.to_le_bytes());
    // Sin compresión (BI_RGB).
    salida.extend_from_slice(&0u32.to_le_bytes());
    salida.extend_from_slice(&tamano_imagen.to_le_bytes());
    salida.extend_from_slice(&[0u8; BYTES_FINALES_DE_CABECERA]);
    let bytes_por_fila = usize::try_from(lado).unwrap_or(0) * BYTES_POR_PIXEL;
    for fila in pixeles.chunks(bytes_por_fila.max(1)).rev() {
        for [r, g, b, a] in fila.as_chunks::<BYTES_POR_PIXEL>().0 {
            salida.extend_from_slice(&[*b, *g, *r, *a]);
        }
    }
    let bytes_mascara = usize::try_from(bytes_fila_mascara * lado).unwrap_or(0);
    salida.resize(salida.len() + bytes_mascara, 0);
    salida
}
