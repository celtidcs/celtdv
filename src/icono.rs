//! Icono original de CeltDV, dibujado por código: esta es su fuente.
//!
//! Un cuadrado de esquinas redondeadas con un degradado azul y, en blanco,
//! una flecha hacia abajo sobre una bandeja: «descargar». Se calcula píxel a
//! píxel con supermuestreo para suavizar los bordes, así que se puede
//! generar a cualquier tamaño sin archivos de imagen.
//!
//! - [`rgba`] da los píxeles para el icono de la ventana (las dos
//!   plataformas).
//! - [`ico`] compone el archivo `.ico` de Windows que se incrusta en el
//!   ejecutable (`recursos/celtdv.ico`, regenerable con
//!   `cargo xtask icono`; una prueba vigila que el archivo guardado coincide
//!   con lo que dibuja este módulo).
//!
//! Lógica pura, sin entrada ni salida.

/// Lado del icono de la ventana, en píxeles.
pub const LADO_VENTANA: u32 = 256;

/// Lados de las imágenes del `.ico`: los que usa el explorador de Windows
/// en sus vistas (16, 32 y 48) y la vista grande (256).
pub const LADOS_ICO: [u32; 4] = [16, 32, 48, 256];

/// Muestras por lado de cada píxel (4 × 4 = 16 muestras).
const SUBMUESTRAS: u32 = 4;

/// Radio de las esquinas, en fracción del lado.
const RADIO_ESQUINA: f64 = 0.22;

/// Color del fondo arriba y abajo (RGB): azul claro a azul oscuro.
const FONDO_ARRIBA: [f64; 3] = [41.0, 150.0, 243.0];
const FONDO_ABAJO: [f64; 3] = [13.0, 71.0, 161.0];

/// Color del dibujo (blanco).
const BLANCO: [f64; 3] = [255.0, 255.0, 255.0];

/// Geometría de la flecha y la bandeja, en fracción del lado.
const ASTIL_X: (f64, f64) = (0.42, 0.58);
const ASTIL_Y: (f64, f64) = (0.16, 0.50);
const PUNTA_Y: (f64, f64) = (0.42, 0.70);
const PUNTA_MEDIO_ANCHO: f64 = 0.24;
const BANDEJA_X: (f64, f64) = (0.22, 0.78);
const BANDEJA_Y: (f64, f64) = (0.76, 0.84);

/// Valor máximo de un canal de color.
const MAXIMO_CANAL: f64 = 255.0;

/// Tamaño de la cabecera BITMAPINFOHEADER.
const TAMANO_CABECERA_BMP: u32 = 40;
/// Tamaño de la cabecera ICONDIR y de cada entrada ICONDIRENTRY.
const TAMANO_DIRECTORIO_ICO: u32 = 6;
const TAMANO_ENTRADA_ICO: u32 = 16;
/// Bits por píxel (BGRA).
const BITS_POR_PIXEL: u16 = 32;

/// Qué cubre un punto (coordenadas en fracción del lado).
fn cubre(x: f64, y: f64) -> (bool, bool) {
    let dentro_fondo = dentro_rectangulo_redondeado(x, y);
    let astil = (ASTIL_X.0..ASTIL_X.1).contains(&x) && (ASTIL_Y.0..ASTIL_Y.1).contains(&y);
    let punta = (PUNTA_Y.0..PUNTA_Y.1).contains(&y) && {
        let medio = PUNTA_MEDIO_ANCHO * (PUNTA_Y.1 - y) / (PUNTA_Y.1 - PUNTA_Y.0);
        (x - 0.5).abs() < medio
    };
    let bandeja =
        (BANDEJA_X.0..BANDEJA_X.1).contains(&x) && (BANDEJA_Y.0..BANDEJA_Y.1).contains(&y);
    (dentro_fondo, dentro_fondo && (astil || punta || bandeja))
}

fn dentro_rectangulo_redondeado(x: f64, y: f64) -> bool {
    let cx = x.clamp(RADIO_ESQUINA, 1.0 - RADIO_ESQUINA);
    let cy = y.clamp(RADIO_ESQUINA, 1.0 - RADIO_ESQUINA);
    (0.0..1.0).contains(&x)
        && (0.0..1.0).contains(&y)
        && (x - cx) * (x - cx) + (y - cy) * (y - cy) <= RADIO_ESQUINA * RADIO_ESQUINA
}

/// Píxeles RGBA (fila a fila, de arriba abajo) de un icono de `lado`.
pub fn rgba(lado: u32) -> Vec<u8> {
    let lado_f = f64::from(lado);
    let muestras = f64::from(SUBMUESTRAS * SUBMUESTRAS);
    let mut pixeles = Vec::with_capacity((lado * lado * 4) as usize);
    for fila in 0..lado {
        for columna in 0..lado {
            let mut fondo = 0.0;
            let mut dibujo = 0.0;
            for sy in 0..SUBMUESTRAS {
                for sx in 0..SUBMUESTRAS {
                    let x = (f64::from(columna) + (f64::from(sx) + 0.5) / f64::from(SUBMUESTRAS))
                        / lado_f;
                    let y =
                        (f64::from(fila) + (f64::from(sy) + 0.5) / f64::from(SUBMUESTRAS)) / lado_f;
                    let (f, d) = cubre(x, y);
                    fondo += f64::from(u8::from(f));
                    dibujo += f64::from(u8::from(d));
                }
            }
            let t = (f64::from(fila) + 0.5) / lado_f;
            let cobertura_dibujo = if fondo > 0.0 { dibujo / fondo } else { 0.0 };
            for canal in 0..3 {
                let azul = FONDO_ARRIBA[canal] + (FONDO_ABAJO[canal] - FONDO_ARRIBA[canal]) * t;
                let valor = azul + (BLANCO[canal] - azul) * cobertura_dibujo;
                pixeles.push(a_canal(valor));
            }
            pixeles.push(a_canal(MAXIMO_CANAL * fondo / muestras));
        }
    }
    pixeles
}

/// Redondea a un canal de 0 a 255.
fn a_canal(valor: f64) -> u8 {
    // Redondeo hacia arriba desde ,5 (igual en todas las plataformas) y
    // acotado a 0..=255 antes de convertir: la conversión es exacta.
    (valor + 0.5).floor().clamp(0.0, MAXIMO_CANAL) as u8
}

/// Archivo `.ico` con una imagen BMP de 32 bits por cada lado de
/// [`LADOS_ICO`] (formato ICONDIR/ICONDIRENTRY y BITMAPINFOHEADER de
/// https://learn.microsoft.com/previous-versions/ms997538(v=msdn.10)).
pub fn ico() -> Vec<u8> {
    let imagenes: Vec<(u32, Vec<u8>)> = LADOS_ICO.iter().map(|l| (*l, imagen_bmp(*l))).collect();
    let mut salida = Vec::new();
    salida.extend_from_slice(&0u16.to_le_bytes());
    salida.extend_from_slice(&1u16.to_le_bytes());
    salida.extend_from_slice(&(imagenes.len() as u16).to_le_bytes());
    let mut desplazamiento = TAMANO_DIRECTORIO_ICO + TAMANO_ENTRADA_ICO * imagenes.len() as u32;
    for (lado, datos) in &imagenes {
        // 256 se escribe como 0 en el byte de la anchura y la altura.
        let byte_lado = u8::try_from(*lado).unwrap_or(0);
        salida.extend_from_slice(&[byte_lado, byte_lado, 0, 0]);
        salida.extend_from_slice(&1u16.to_le_bytes());
        salida.extend_from_slice(&BITS_POR_PIXEL.to_le_bytes());
        salida.extend_from_slice(&(datos.len() as u32).to_le_bytes());
        salida.extend_from_slice(&desplazamiento.to_le_bytes());
        desplazamiento += datos.len() as u32;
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
    let bytes_fila_mascara = lado.div_ceil(32) * 4;
    let tamano_imagen = lado * lado * 4 + bytes_fila_mascara * lado;
    let mut salida = Vec::new();
    salida.extend_from_slice(&TAMANO_CABECERA_BMP.to_le_bytes());
    salida.extend_from_slice(&(lado as i32).to_le_bytes());
    // La altura cuenta la imagen y la máscara.
    salida.extend_from_slice(&((lado * 2) as i32).to_le_bytes());
    salida.extend_from_slice(&1u16.to_le_bytes());
    salida.extend_from_slice(&BITS_POR_PIXEL.to_le_bytes());
    salida.extend_from_slice(&0u32.to_le_bytes());
    salida.extend_from_slice(&tamano_imagen.to_le_bytes());
    salida.extend_from_slice(&[0u8; 16]);
    for fila in (0..lado).rev() {
        for columna in 0..lado {
            let i = ((fila * lado + columna) * 4) as usize;
            if let Some(p) = pixeles.get(i..i + 4) {
                salida.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
    }
    salida.resize(salida.len() + (bytes_fila_mascara * lado) as usize, 0);
    salida
}

#[cfg(test)]
mod pruebas;
