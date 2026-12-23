//! Avatar de un perfil (AD-114): un degradado de dos tonos tramado en cuadros, distinto según su
//! id. No lleva la inicial: el nombre va al lado o en su aviso.

use gpui::{Div, Length, ObjectFit, Pixels, RenderImage, div, img, prelude::*};
use std::sync::{Arc, OnceLock};

/// Cuadros por lado y píxeles de cada uno: a 256 px no se emborrona en Televisión.
const CELLS: u32 = 16;
const CELL: u32 = 16;
/// Tono oscuro y claro de cada familia.
const TONES: [(u32, u32); 6] = [
    (0x2F4F8F, 0x9CC3F5),
    (0x5B3A86, 0xD9A8E8),
    (0x1F5F4E, 0xA8DDB0),
    (0xA33B2E, 0xF6B26B),
    (0x8A5A14, 0xF7DC7A),
    (0x46505C, 0xC4CDD6),
];
/// Pasos de color entre los dos tonos; el tramado los mezcla.
const STEPS: f32 = 3.;
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/// Cada tono sale desde una de las cuatro esquinas.
const VARIANTS: usize = TONES.len() * 4;

fn variant(id: i64) -> usize {
    id.rem_euclid(VARIANTS as i64) as usize
}

/// Cuánto del tono claro lleva un cuadro, en pasos enteros de 0 a `STEPS`.
fn level(x: u32, y: u32, corner: usize) -> f32 {
    let last = CELLS - 1;
    let along = |at: u32, flip: bool| if flip { last - at } else { at } as f32 / last as f32;
    let t = (along(x, corner & 1 == 1) + along(y, corner & 2 == 2)) / 2.;
    let threshold = (f32::from(BAYER[(y % 4) as usize][(x % 4) as usize]) + 0.5) / 16.;
    (t * STEPS + threshold).floor().min(STEPS)
}

fn pixels(variant: usize) -> image::RgbaImage {
    let (dark, light) = TONES[variant % TONES.len()];
    let corner = variant / TONES.len();
    image::RgbaImage::from_fn(CELLS * CELL, CELLS * CELL, |x, y| {
        let mix = level(x / CELL, y / CELL, corner) / STEPS;
        let channel = |shift: u32| {
            let of = |tone: u32| (tone >> shift & 0xFF) as f32;
            (of(dark) + (of(light) - of(dark)) * mix) as u8
        };
        // GPUI espera azul, verde, rojo y alfa.
        image::Rgba([channel(0), channel(8), channel(16), 0xFF])
    })
}

/// La imagen se crea una vez: GPUI guarda una textura por cada una.
fn picture(variant: usize) -> Arc<RenderImage> {
    static MADE: [OnceLock<Arc<RenderImage>>; VARIANTS] = [const { OnceLock::new() }; VARIANTS];
    MADE[variant]
        .get_or_init(|| {
            let frame = image::Frame::new(pixels(variant));
            Arc::new(RenderImage::new(smallvec::smallvec![frame]))
        })
        .clone()
}

/// El círculo; quien lo usa pone el tamaño.
pub(crate) fn avatar(id: i64) -> Div {
    div().flex_none().rounded_full().child(
        img(picture(variant(id)))
            .size_full()
            .rounded_full()
            .object_fit(ObjectFit::Cover),
    )
}

/// El círculo con `room` alrededor para el anillo de foco: se pinta por dentro del elemento, y sin
/// ese hueco la imagen lo taparía. El margen negativo lo descuenta, así que no cambia de sitio.
pub(crate) fn ringed_avatar(id: i64, size: impl Into<Length>, room: Pixels) -> Div {
    let face = avatar(id)
        .size(size.into())
        .debug_selector(|| "avatar-face".into());
    div()
        .debug_selector(|| "avatar-ring".into())
        .flex_none()
        .rounded_full()
        .p(room)
        .m(-room)
        .child(face)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_profiles_look_different_and_any_id_has_one() {
        let first: Vec<_> = (0..VARIANTS).map(pixels).collect();
        for (i, a) in first.iter().enumerate() {
            assert!(first[i + 1..].iter().all(|b| a != b), "{i} se repite");
        }
        assert_eq!(variant(-1), VARIANTS - 1);
        assert_eq!(variant(i64::MAX), variant(i64::MAX % VARIANTS as i64));
    }
}
