//! # Captura de pantalla por software
//!
//! Pinta en memoria, sin GPU, los triángulos que `egui` entrega tras teselar un fotograma, con
//! el mismo modelo que su pintor de verdad: color de vértice interpolado multiplicado por el de
//! la textura, colores premultiplicados por alfa, mezcla «fuente más destino por uno menos alfa
//! de la fuente» y recorte por el rectángulo de cada primitiva. La mezcla se hace en el espacio
//! de color de los propios valores (gamma), como hace `egui_glow` sobre un búfer sin sRGB.
//!
//! No es una réplica exacta de la GPU: el muestreo de texturas es por el texel más cercano, sin
//! filtrado lineal, y los bordes suavizados pueden diferir en una unidad de color. Basta para ver
//! qué hay en pantalla y para comprobar colores en el interior de las figuras.

use super::texturas::{Imagen, Texturas};

/// Alfa máximo de un color de 8 bits.
const ALFA_MAXIMO: f32 = 255.0;

/// Pinta las primitivas sobre una imagen del tamaño dado, partiendo del fondo indicado.
///
/// # Parámetros
/// - `primitivas`: lo que devuelve `egui::Context::tessellate`, en puntos.
/// - `texturas`: las texturas vivas de la sesión.
/// - `ancho`, `alto`: tamaño de la imagen, en píxeles.
/// - `pixeles_por_punto`: escala de puntos a píxeles.
/// - `fondo`: color con que empieza la imagen.
///
/// # Devuelve
/// La imagen pintada. Las primitivas que no son mallas (llamadas de pintado propias) se omiten.
pub(crate) fn pintar(
    primitivas: &[egui::ClippedPrimitive],
    texturas: &Texturas,
    ancho: usize,
    alto: usize,
    pixeles_por_punto: f32,
    fondo: egui::Color32,
) -> Imagen {
    let mut lienzo = Imagen::lisa(ancho, alto, fondo);
    for primitiva in primitivas {
        let egui::epaint::Primitive::Mesh(malla) = &primitiva.primitive else {
            continue;
        };
        let recorte = egui::Rect::from_min_max(
            (primitiva.clip_rect.min.to_vec2() * pixeles_por_punto).to_pos2(),
            (primitiva.clip_rect.max.to_vec2() * pixeles_por_punto).to_pos2(),
        );
        let textura = texturas.imagen(malla.texture_id);
        for triangulo in malla.indices.as_chunks::<3>().0 {
            let vertices = [
                malla.vertices.get(triangulo[0] as usize),
                malla.vertices.get(triangulo[1] as usize),
                malla.vertices.get(triangulo[2] as usize),
            ];
            if let [Some(a), Some(b), Some(c)] = vertices {
                pintar_triangulo(&mut lienzo, [a, b, c], textura, recorte, pixeles_por_punto);
            }
        }
    }
    lienzo
}

/// Un vértice ya en píxeles.
#[derive(Clone, Copy)]
struct VerticeEnPixeles {
    /// Posición, en píxeles.
    posicion: egui::Pos2,
    /// Coordenada de textura, normalizada de 0 a 1.
    uv: egui::Pos2,
    /// Color premultiplicado, en flotante de 0 a 255.
    color: [f32; 4],
}

/// Convierte un vértice de `egui` a píxeles.
fn en_pixeles(vertice: &egui::epaint::Vertex, escala: f32) -> VerticeEnPixeles {
    let [r, g, b, a] = vertice.color.to_array();
    VerticeEnPixeles {
        posicion: (vertice.pos.to_vec2() * escala).to_pos2(),
        uv: vertice.uv,
        color: [r as f32, g as f32, b as f32, a as f32],
    }
}

/// Función de borde: el doble del área con signo del triángulo `a`, `b`, `p`.
fn borde(a: egui::Pos2, b: egui::Pos2, p: egui::Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

/// Regla de relleno: un píxel justo sobre un borde se pinta en uno solo de los dos triángulos
/// que lo comparten.
///
/// Dos triángulos vecinos con la misma orientación recorren su borde común en sentidos opuestos,
/// y esta condición es cierta exactamente para uno de los dos sentidos. Sin ella, los bordes
/// interiores de una figura translúcida se pintarían dos veces y saldrían más oscuros.
fn borde_incluye_sus_puntos(a: egui::Pos2, b: egui::Pos2) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    dy > 0.0 || (dy == 0.0 && dx < 0.0)
}

/// Pinta un triángulo con su color interpolado y su textura, recortado.
fn pintar_triangulo(
    lienzo: &mut Imagen,
    vertices: [&egui::epaint::Vertex; 3],
    textura: Option<&Imagen>,
    recorte: egui::Rect,
    escala: f32,
) {
    let mut v = vertices.map(|vertice| en_pixeles(vertice, escala));
    let mut area = borde(v[0].posicion, v[1].posicion, v[2].posicion);
    if area == 0.0 || !area.is_finite() {
        return;
    }
    if area < 0.0 {
        v.swap(1, 2);
        area = -area;
    }
    let caja = egui::Rect::from_points(&[v[0].posicion, v[1].posicion, v[2].posicion])
        .intersect(recorte)
        .intersect(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(lienzo.ancho() as f32, lienzo.alto() as f32),
        ));
    if !caja.is_positive() {
        return;
    }
    let bordes = [(1, 2), (2, 0), (0, 1)];
    let incluye = bordes.map(|(i, j)| borde_incluye_sus_puntos(v[i].posicion, v[j].posicion));
    for y in (caja.min.y.floor() as usize)..(caja.max.y.ceil() as usize) {
        for x in (caja.min.x.floor() as usize)..(caja.max.x.ceil() as usize) {
            let centro = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            if !recorte.contains(centro) {
                continue;
            }
            let pesos = bordes.map(|(i, j)| borde(v[i].posicion, v[j].posicion, centro));
            let dentro = pesos
                .iter()
                .zip(incluye)
                .all(|(peso, incluye)| *peso > 0.0 || (*peso == 0.0 && incluye));
            if !dentro {
                continue;
            }
            let pesos = pesos.map(|peso| peso / area);
            let fuente = color_en(&v, pesos, textura);
            if let Some(destino) = lienzo.pixel(x, y) {
                lienzo.poner(x, y, mezclar(fuente, destino));
            }
        }
    }
}

/// El color premultiplicado de la fuente en un punto del triángulo.
fn color_en(v: &[VerticeEnPixeles; 3], pesos: [f32; 3], textura: Option<&Imagen>) -> [f32; 4] {
    let mut color = [0.0; 4];
    for (canal, valor) in color.iter_mut().enumerate() {
        *valor = (0..3).map(|k| v[k].color[canal] * pesos[k]).sum();
    }
    let Some(textura) = textura else {
        return color;
    };
    let u: f32 = (0..3).map(|k| v[k].uv.x * pesos[k]).sum();
    let w: f32 = (0..3).map(|k| v[k].uv.y * pesos[k]).sum();
    let texel = muestra(textura, u, w);
    for (canal, valor) in color.iter_mut().enumerate() {
        *valor = *valor * texel[canal] as f32 / ALFA_MAXIMO;
    }
    color
}

/// El texel más cercano a la coordenada de textura dada.
fn muestra(textura: &Imagen, u: f32, v: f32) -> [u8; 4] {
    let columna = ((u * textura.ancho() as f32).floor().max(0.0) as usize)
        .min(textura.ancho().saturating_sub(1));
    let fila = ((v * textura.alto() as f32).floor().max(0.0) as usize)
        .min(textura.alto().saturating_sub(1));
    textura
        .pixel(columna, fila)
        .map(|color| color.to_array())
        .unwrap_or([0; 4])
}

/// Mezcla un color premultiplicado sobre otro: fuente + destino × (1 − alfa de la fuente).
pub(crate) fn mezclar(fuente: [f32; 4], destino: egui::Color32) -> egui::Color32 {
    let restante = 1.0 - (fuente[3] / ALFA_MAXIMO).clamp(0.0, 1.0);
    let destino = destino.to_array();
    let canal = |k: usize| {
        (fuente[k] + destino[k] as f32 * restante)
            .round()
            .clamp(0.0, ALFA_MAXIMO) as u8
    };
    egui::Color32::from_rgba_premultiplied(canal(0), canal(1), canal(2), canal(3))
}
