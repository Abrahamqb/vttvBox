//! Tokens visuales (diseno.md, AD-38 y AD-42). Fondos sólidos y neutros; el único degradado es
//! el oscurecido que hace legible el texto sobre una foto (`photo_shade`).
//! Solo se declara lo que alguien usa; los valores aún sin consumidor (radios, escala de 4 px,
//! cristal) viven en diseno.md y AD-42, y cada historia los añade cuando los necesite.

use gpui::{
    App, Div, FontWeight, Image, IndentAdjustment, LineFragment, ObjectFit, Pixels, Rems, Rgba,
    Stateful, Window, div, hsla, img, linear_color_stop, linear_gradient, prelude::*, px, rems,
    rgb, rgba,
};
use std::sync::Arc;

/// Tamaño base del rem y factor del modo televisión (HU-10).
pub const BASE_REM: f32 = 16.;
pub fn scale(mode: application::DisplayMode) -> f32 {
    match mode {
        application::DisplayMode::Desktop => 1.,
        application::DisplayMode::Television => 1.25,
    }
}

// Superficies.
pub fn bg() -> Rgba {
    rgb(0x111315)
}
pub fn surface_color() -> Rgba {
    rgb(0x1B1E21)
}
pub fn surface_2() -> Rgba {
    rgb(0x25292D)
}
/// Fondo del área de vídeo: no es cromo de interfaz.
pub fn video_bg() -> Rgba {
    rgb(0x000000)
}
/// Fondo de un elemento activable bajo el puntero (CA-12.1).
pub fn hover() -> Rgba {
    rgb(0x32373C)
}
/// Puntero de mano y fondo resaltado al pasar el ratón sobre un elemento activable. Uno ya
/// seleccionado que quiere conservar su color no lo usa.
pub fn pointer(el: Stateful<Div>) -> Stateful<Div> {
    el.cursor_pointer().hover(|el| el.bg(hover()))
}
/// Velo plano y uniforme (no degradado) detrás de un diálogo modal: el fondo se lee, pero no
/// compite con el panel.
pub fn scrim() -> Rgba {
    rgba(0x111315D9)
}
/// Alto de la banda con foto (Inicio y fichas), como parte del alto de la ventana.
pub const HERO_HEIGHT: f32 = 0.66;
/// Opacidad del oscurecido bajo el texto: llega a 4,5:1 aunque la foto sea blanca.
const SHADE_ALPHA: f32 = 0.72;
/// Tramo máximo del ancho en el que el oscurecido lateral se aclara hasta dejar la foto limpia.
const SHADE_FADE: f32 = 0.45;
/// Capas que se relevan para aclararlo: GPUI solo da dos paradas por degradado, y con una sola
/// capa se veía una línea donde empezaba a aclarar.
const SHADE_STEPS: usize = 4;

/// Opacidad, inicio y fin de cada capa lateral. Juntas dan `SHADE_ALPHA` hasta `edge`.
fn side_shade(edge: f32) -> [(f32, f32, f32); SHADE_STEPS] {
    let alpha = 1. - (1. - SHADE_ALPHA).powf(1. / SHADE_STEPS as f32);
    let span = SHADE_FADE.min(1. - edge);
    let step = span / (2. * SHADE_STEPS as f32);
    std::array::from_fn(|i| {
        let start = edge + step * i as f32;
        (alpha, start, start + span - step * (SHADE_STEPS - 1) as f32)
    })
}
/// Abajo la foto se funde con la página: opaco hasta `SHADE_SOLID` y, por encima, capas cada vez
/// más débiles y más altas (opacidad y dónde queda limpia), para que no empiece en una línea.
/// Ninguna pasa del 30 % de la banda (AD-88).
const SHADE_SOLID: f32 = 0.02;
const SHADE_FOOT: [(f32, f32); 4] = [(1., 0.13), (0.6, 0.19), (0.35, 0.245), (0.15, 0.30)];

/// Tono oscuro sacado de la foto para su oscurecido lateral (AD-88): el matiz dominante, pesando
/// más la izquierda y abajo, que es lo que se oscurece. Sin un matiz claro, el fondo neutro.
pub fn photo_tint(bytes: &[u8]) -> Rgba {
    // Se reduce antes de mirar los píxeles; se llama fuera del hilo de la interfaz.
    image::load_from_memory(bytes).map_or_else(
        |_| bg(),
        |photo| tint_of(&photo.thumbnail(48, 48).to_rgb8()),
    )
}

fn tint_of(photo: &image::RgbImage) -> Rgba {
    /// Peso, vector del matiz y saturación acumulados por cada franja de 30 grados.
    const BUCKETS: usize = 12;
    let (width, height) = photo.dimensions();
    let mut total = 0.;
    let mut buckets = [[0.0_f32; 4]; BUCKETS];
    for (x, y, pixel) in photo.enumerate_pixels() {
        let weight = 1. + (1. - x as f32 / width as f32) + y as f32 / height as f32;
        total += weight;
        let [r, g, b] = pixel.0.map(|c| f32::from(c) / 255.);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let (chroma, light) = (max - min, (max + min) / 2.);
        // Fuera casi negros, casi blancos y grises: no dicen de qué color es la foto.
        if !(0.08..=0.92).contains(&light) || chroma < 0.08 {
            continue;
        }
        let saturation = chroma / (1. - (2. * light - 1.).abs());
        if saturation < 0.2 {
            continue;
        }
        let sector = if max == r {
            ((g - b) / chroma).rem_euclid(6.)
        } else if max == g {
            (b - r) / chroma + 2.
        } else {
            (r - g) / chroma + 4.
        };
        let angle = (sector * 60.).to_radians();
        let bucket = &mut buckets[(sector * 2.) as usize % BUCKETS];
        bucket[0] += weight;
        bucket[1] += weight * angle.cos();
        bucket[2] += weight * angle.sin();
        bucket[3] += weight * saturation;
    }
    // La franja que más pesa junto a sus dos vecinas: un solo matiz, nunca la mezcla de dos.
    let cluster = (0..BUCKETS)
        .map(|i| {
            [BUCKETS - 1, 0, 1]
                .map(|step| buckets[(i + step) % BUCKETS])
                .iter()
                .fold([0.0_f32; 4], |sum, b| {
                    std::array::from_fn(|k| sum[k] + b[k])
                })
        })
        .max_by(|a, b| a[0].total_cmp(&b[0]))
        .unwrap_or_default();
    let [weight, x, y, saturation] = cluster;
    if weight < total * 0.12 {
        return bg();
    }
    let hue = y.atan2(x).to_degrees().rem_euclid(360.) / 360.;
    hsla(hue, (saturation / weight).min(0.45), 0.1, 1.).into()
}

/// Aire a la derecha de todas las pantallas y, en Escritorio, a la izquierda de la marca (rem).
pub const EDGE: f32 = 1.5;
/// Margen izquierdo del contenido en todas las pantallas (rem): deja sitio a la barra lateral,
/// que en televisión no está. El modo se reconoce por el tamaño del rem.
pub fn left_rems(rem: Pixels) -> f32 {
    if f32::from(rem) > BASE_REM { 3. } else { 7.5 }
}
pub fn content_left(window: &Window) -> Rems {
    rems(left_rems(window.rem_size()))
}
/// Donde empieza la marca: en televisión, con el contenido; en escritorio, sobre la barra lateral.
pub fn header_left(window: &Window) -> Rems {
    if f32::from(window.rem_size()) > BASE_REM {
        content_left(window)
    } else {
        rems(EDGE)
    }
}

/// Columnas de al menos `min` que caben en `width` y el ancho que las hace llenarlo (rem).
pub fn columns(width: f32, min: f32, gap: f32) -> (usize, f32) {
    let cols = (((width + gap) / (min + gap)).floor() as usize).max(1);
    let size = (width - (cols - 1) as f32 * gap) / cols as f32;
    (cols, size.max(min))
}

/// Título de una pantalla: el mismo tamaño en todas.
pub fn screen_title(text: &'static str) -> Div {
    div().text_2xl().font_weight(FontWeight::BOLD).child(text)
}

/// El mayor tamaño (rem), sin pasar de `big`, con el que `name` cabe en dos líneas de `width`
/// sin partir ninguna palabra.
pub fn title_size(name: &str, big: f32, width: Pixels, window: &Window, cx: &App) -> f32 {
    let mut font = window.text_style().font();
    font.weight = FontWeight::BOLD;
    let rem = window.rem_size();
    let sizes = [1., 0.85, 0.7, 0.55].map(|step| big * step);
    sizes
        .into_iter()
        .find(|&size| {
            let mut wrapper = cx
                .text_system()
                .line_wrapper(font.clone(), rems(size).to_pixels(rem));
            let mut breaks = |text: &str| {
                wrapper
                    .wrap_line(
                        &[LineFragment::text(text)],
                        width,
                        IndentAdjustment::NoIndent,
                    )
                    .count()
            };
            breaks(name) < 2 && name.split_whitespace().all(|word| breaks(word) == 0)
        })
        .unwrap_or(sizes[3])
}

/// Cuánto se mete la foto por dentro del oscurecido, para que el redondeo a píxeles no la deje
/// asomar por debajo (CA-57.6).
const PHOTO_INSET: f32 = 2.;

/// La foto de una banda bajo su oscurecido.
pub fn photo(image: Arc<Image>, tint: Rgba, edge: f32) -> Div {
    let clip = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom(px(PHOTO_INSET))
        .overflow_hidden()
        .child(img(image).size_full().object_fit(ObjectFit::Cover));
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(clip)
        .children(photo_shade(tint, edge))
}

/// Dónde acaba la columna de texto sobre una foto, en fracción del ancho: a 48 rem del margen y
/// sin pasar del 60 %. Hasta ahí llega la parte densa del oscurecido.
pub fn text_edge(window: &Window) -> f32 {
    let rem = window.rem_size();
    let right: Pixels = content_left(window).to_pixels(rem) + rems(48.).to_pixels(rem);
    (f32::from(right) / f32::from(window.viewport_size().width)).min(0.6)
}

/// Oscurecido funcional sobre una foto (AD-38, AD-88): denso a la izquierda hasta `edge`, donde
/// va el texto, con el tono `tint` de la foto; y corto abajo, donde termina en el fondo neutro.
pub fn photo_shade(tint: Rgba, edge: f32) -> Vec<Div> {
    let layer = |angle, color: Rgba, alpha: f32, from: f32, to: f32| {
        div()
            .debug_selector(|| "photo-shade".into())
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(linear_gradient(
                angle,
                linear_color_stop(Rgba { a: alpha, ..color }, from),
                linear_color_stop(Rgba { a: 0., ..color }, to),
            ))
    };
    side_shade(edge)
        .map(|(alpha, start, end)| layer(90., tint, alpha, start, end))
        .into_iter()
        .chain(SHADE_FOOT.map(|(alpha, end)| layer(0., bg(), alpha, SHADE_SOLID, end)))
        .collect()
}

/// Opacidad que dejan las dos capas de `photo_shade` en `x` (desde la izquierda) y `foot` (desde
/// abajo), ambos en fracción de la banda.
#[cfg(test)]
fn shade_alpha(x: f32, foot: f32, edge: f32) -> f32 {
    let side = 1.
        - side_shade(edge)
            .iter()
            .map(|(a, start, end)| 1. - a * (1. - ((x - start) / (end - start)).clamp(0., 1.)))
            .product::<f32>();
    let under = 1.
        - SHADE_FOOT
            .iter()
            .map(|(a, end)| {
                1. - a * (1. - ((foot - SHADE_SOLID) / (end - SHADE_SOLID)).clamp(0., 1.))
            })
            .product::<f32>();
    1. - (1. - side) * (1. - under)
}
/// Contraste de `text()` sobre una foto blanca ya oscurecida, en `x` y `foot` de la banda.
#[cfg(test)]
pub(crate) fn contrast_over_white_photo(x: f32, foot: f32, edge: f32) -> f32 {
    let alpha = shade_alpha(x, foot, edge);
    let page = bg();
    let under = [page.r, page.g, page.b].map(|c| c * alpha + (1. - alpha));
    let luminance = |c: [f32; 3]| {
        let [r, g, b] = c.map(|v| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let fg = text();
    (luminance([fg.r, fg.g, fg.b]) + 0.05) / (luminance(under) + 0.05)
}

/// Indicador de un destacado que no se muestra: 3:1 sobre la portada velada.
pub fn dot_idle() -> Rgba {
    rgba(0xF2F3F4C0)
}
/// Cristal de los paneles flotantes (AD-38).
pub fn glass_panel() -> Rgba {
    Rgba {
        a: 0.88,
        ..rgb(0x171A1D)
    }
}
/// Tinte uniforme para superponer los controles al vídeo (AD-42).
pub fn video_glass() -> Rgba {
    Rgba { a: 0.72, ..bg() }
}
pub fn border() -> Rgba {
    rgb(0x3A4045)
}
/// Borde fino claro de un control de cristal (diseno.md).
pub fn glass_border() -> Rgba {
    rgba(0xF2F3F440)
}

/// Relleno marfil del botón principal y del destino activo de la barra lateral.
pub fn ivory() -> Rgba {
    rgb(0xF8F1DE)
}
pub fn ivory_hover() -> Rgba {
    rgb(0xE8DFC6)
}
/// Texto e icono sobre el marfil.
pub fn on_ivory() -> Rgba {
    rgb(0x111315)
}

// Texto.
pub fn text() -> Rgba {
    rgb(0xF2F3F4)
}
pub fn text_secondary() -> Rgba {
    rgb(0xB8BEC4)
}
pub fn text_disabled() -> Rgba {
    rgb(0x777F86)
}

// Color semántico.
pub fn accent() -> Rgba {
    rgb(0x8AB4F8)
}
pub fn error() -> Rgba {
    rgb(0xFF8178)
}
pub fn warning() -> Rgba {
    rgb(0xF2C66D)
}
/// Relleno de la selección; va con borde de acento.
pub fn selection_fill() -> Rgba {
    rgb(0x293746)
}
/// Fondo sólido del avatar de un perfil (CA-23.7): uno de seis tonos apagados según su id, con
/// la inicial en `text()`.
pub fn avatar(id: i64) -> Rgba {
    const TONES: [u32; 6] = [0x3B5B8C, 0x6B4A8F, 0x2F6F5E, 0x8A4B3A, 0x7A5F1F, 0x56606B];
    rgb(TONES[id.rem_euclid(6) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Rgba) -> f32 {
        let f = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }

    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn columns_fill_the_width_and_never_shrink_below_the_minimum() {
        for width in [21., 30.5, 43.5, 51., 72.75] {
            let (cols, size) = columns(width, 10., 1.);
            assert!(size >= 10., "{width}: {size}");
            let used = cols as f32 * size + (cols - 1) as f32;
            assert!((used - width).abs() < 0.01, "{width}: {used}");
        }
        assert_eq!(columns(5., 10., 1.), (1, 10.));
    }

    #[test]
    fn text_tokens_reach_4_5_on_every_surface() {
        let glass = glass_panel();
        let over_white = Rgba {
            r: glass.r * glass.a + 1. - glass.a,
            g: glass.g * glass.a + 1. - glass.a,
            b: glass.b * glass.a + 1. - glass.a,
            a: 1.,
        };
        let check = |name: &str, fg: Rgba, on: &str, surface: Rgba| {
            let ratio = contrast(fg, surface);
            assert!(ratio >= 4.5, "{name} sobre {on}: {ratio:.2}:1 < 4,5:1");
        };
        for (n, fg) in [("text", text()), ("text_secondary", text_secondary())] {
            for (on, s) in [
                ("bg", bg()),
                ("surface", surface_color()),
                ("surface_2", surface_2()),
                ("glass_panel sobre blanco", over_white),
                ("selection_fill", selection_fill()),
                ("hover", hover()),
            ] {
                check(n, fg, on, s);
            }
        }
        for (n, fg) in [
            ("error", error()),
            ("warning", warning()),
            ("accent", accent()),
        ] {
            check(n, fg, "surface_2", surface_2());
            check(n, fg, "hover", hover());
        }
        check("text_disabled", text_disabled(), "bg", bg());
    }

    #[test]
    fn the_initial_reaches_4_5_on_every_avatar_tone() {
        for id in 0..6 {
            let ratio = contrast(text(), avatar(id));
            assert!(ratio >= 4.5, "avatar {id}: {ratio:.2}:1 < 4,5:1");
        }
        assert_eq!(avatar(-1), avatar(5));
    }

    #[test]
    fn text_on_ivory_reaches_4_5_at_rest_and_under_the_pointer() {
        for surface in [ivory(), ivory_hover()] {
            let ratio = contrast(on_ivory(), surface);
            assert!(ratio >= 4.5, "texto sobre marfil: {ratio:.2}:1 < 4,5:1");
        }
    }

    fn over_white(color: Rgba, alpha: f32) -> Rgba {
        let mix = |c: f32| c * alpha + (1. - alpha);
        Rgba {
            r: mix(color.r),
            g: mix(color.g),
            b: mix(color.b),
            a: 1.,
        }
    }

    #[test]
    fn the_photo_shade_keeps_text_at_4_5_over_white_and_leaves_the_rest_clean() {
        for edge in [0.3, 0.46, 0.6] {
            for x in [0., edge] {
                for foot in [0., 0.3, 1.] {
                    let cover = over_white(bg(), shade_alpha(x, foot, edge));
                    let ratio = contrast(text(), cover);
                    assert!(ratio >= 4.5, "{edge} {x} {foot}: {ratio:.2}:1 < 4,5:1");
                }
            }
            assert!(
                shade_alpha(1., 1., edge) < 1e-4,
                "arriba a la derecha, limpia"
            );
            assert_eq!(
                shade_alpha(1., 0., edge),
                1.,
                "abajo se funde con la página"
            );
            let onset = shade_alpha(edge, 1., edge) - shade_alpha(edge + 0.03, 1., edge);
            assert!(onset < 0.03, "empieza a aclarar sin quiebro: {onset}");
            assert!(
                shade_alpha(1., 0.30, edge) < 1e-4,
                "el pie no pasa del 30 % de la banda"
            );
            let onset = shade_alpha(1., 0.27, edge) - shade_alpha(1., 0.30, edge);
            assert!(onset < 0.02, "el pie empieza sin quiebro: {onset}");
        }
    }

    #[test]
    fn the_foot_of_the_photo_ends_in_the_neutral_page_whatever_its_tint() {
        let tint = rgb(0x300000);
        let foot = |color: Rgba| {
            let mut layers = photo_shade(color, 0.5);
            layers
                .split_off(SHADE_STEPS)
                .iter_mut()
                .map(|layer| layer.style().background.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(foot(tint), foot(bg()));
        assert_eq!(foot(tint).len(), SHADE_FOOT.len());
    }

    #[test]
    fn an_idle_dot_reaches_3_at_the_foot_of_a_white_photo() {
        // Los indicadores van abajo a la derecha, a menos de un 8 % del borde.
        let cover = over_white(bg(), shade_alpha(0.97, 0.08, 0.6));
        let dot = dot_idle();
        let mix = |c: f32, under: f32| c * dot.a + under * (1. - dot.a);
        let dot = Rgba {
            r: mix(dot.r, cover.r),
            g: mix(dot.g, cover.g),
            b: mix(dot.b, cover.b),
            a: 1.,
        };
        let ratio = contrast(dot, cover);
        assert!(ratio >= 3., "indicador inactivo: {ratio:.2}:1 < 3:1");
    }

    #[test]
    fn the_photo_tint_keeps_one_dark_hue_that_text_can_be_read_on() {
        use image::{Rgb, RgbImage};
        let flat = |color: [u8; 3]| tint_of(&RgbImage::from_pixel(32, 18, Rgb(color)));
        let halves = tint_of(&RgbImage::from_fn(32, 18, |x, _| {
            Rgb(if x < 16 { [200, 30, 30] } else { [30, 200, 30] })
        }));
        let green = flat([30, 200, 30]);
        let red = flat([200, 30, 30]);
        assert!(green.g > green.r && green.g > green.b, "{green:?}");
        assert!(red.r > red.g && red.r > red.b, "{red:?}");
        assert!(
            halves.r > 1.5 * halves.g,
            "gana la izquierda, sin mezclar: {halves:?}"
        );
        for neutral in [[128, 128, 128], [255, 255, 255], [0, 0, 0]] {
            assert_eq!(flat(neutral), bg(), "{neutral:?}");
        }
        for hue in 0..36 {
            let pure: Rgba = hsla(hue as f32 / 36., 1., 0.5, 1.).into();
            let tint = flat([pure.r, pure.g, pure.b].map(|c| (c * 255.) as u8));
            assert_ne!(tint, bg());
            let under_text = contrast(text(), over_white(tint, SHADE_ALPHA));
            assert!(
                under_text >= 4.5,
                "{hue}: {under_text:.2}:1 sobre foto blanca"
            );
            let row = contrast(text_secondary(), tint);
            assert!(row >= 4.5, "{hue}: {row:.2}:1 en las filas");
        }
    }

    #[test]
    fn the_photo_tint_reads_a_jpeg_and_ignores_a_broken_one() {
        let photo = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            320,
            180,
            image::Rgb([30, 180, 40]),
        ));
        let mut jpeg = std::io::Cursor::new(Vec::new());
        photo.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
        let tint = photo_tint(&jpeg.into_inner());
        assert!(tint.g > tint.r && tint.g > tint.b, "{tint:?}");
        assert_eq!(photo_tint(b"no es una imagen"), bg());
    }

    #[test]
    fn band_text_reaches_4_5_over_pure_white_video() {
        let glass = video_glass();
        let blend = |c: f32, below: f32| c * glass.a + below * (1. - glass.a);
        let over_white = Rgba {
            r: blend(glass.r, 1.),
            g: blend(glass.g, 1.),
            b: blend(glass.b, 1.),
            a: 1.,
        };
        let ratio = contrast(text(), over_white);
        assert!(
            ratio >= 4.5,
            "text sobre video_glass y blanco: {ratio:.2}:1 < 4,5:1"
        );
    }
}
