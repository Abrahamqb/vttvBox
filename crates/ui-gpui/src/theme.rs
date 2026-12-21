//! Tokens visuales (diseno.md, AD-38 y AD-42). Fondos sólidos y neutros; el único degradado es
//! el oscurecido que hace legible el texto sobre una foto (`photo_shade`).
//! Solo se declara lo que alguien usa; los valores aún sin consumidor (radios, escala de 4 px,
//! cristal) viven en diseno.md y AD-42, y cada historia los añade cuando los necesite.

use gpui::{
    Div, Pixels, Rems, Rgba, Stateful, Window, div, linear_color_stop, linear_gradient, prelude::*,
    rems, rgb, rgba,
};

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
/// Tramo del ancho en el que el oscurecido lateral se aclara hasta dejar la foto limpia.
const SHADE_FADE: f32 = 0.35;
/// Abajo la foto se funde con la página: opaco hasta el primer valor y limpio desde el segundo.
const SHADE_FOOT: (f32, f32) = (0.02, 0.45);

/// Margen izquierdo del contenido sobre una foto: deja sitio a la barra lateral, que en
/// televisión no está.
pub fn content_left(window: &Window) -> Rems {
    if f32::from(window.rem_size()) > BASE_REM {
        rems(3.)
    } else {
        rems(7.5)
    }
}

/// Dónde acaba la columna de texto sobre una foto, en fracción del ancho: a 48 rem del margen y
/// sin pasar del 60 %. Hasta ahí llega la parte densa del oscurecido.
pub fn text_edge(window: &Window) -> f32 {
    let rem = window.rem_size();
    let right: Pixels = content_left(window).to_pixels(rem) + rems(48.).to_pixels(rem);
    (f32::from(right) / f32::from(window.viewport_size().width)).min(0.6)
}

/// Oscurecido funcional sobre una foto (AD-38): denso a la izquierda hasta `edge`, donde va el
/// texto, y abajo, donde la foto se funde con la página, que es del color `color`.
pub fn photo_shade(color: Rgba, edge: f32) -> [Div; 2] {
    let clear = Rgba { a: 0., ..color };
    let layer = |angle, from: (Rgba, f32), to: (Rgba, f32)| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(linear_gradient(
                angle,
                linear_color_stop(from.0, from.1),
                linear_color_stop(to.0, to.1),
            ))
    };
    let dense = Rgba {
        a: SHADE_ALPHA,
        ..color
    };
    [
        layer(90., (dense, edge), (clear, (edge + SHADE_FADE).min(1.))),
        layer(0., (color, SHADE_FOOT.0), (clear, SHADE_FOOT.1)),
    ]
}

/// Opacidad que dejan las dos capas de `photo_shade` en `x` (desde la izquierda) y `foot` (desde
/// abajo), ambos en fracción de la banda.
#[cfg(test)]
fn shade_alpha(x: f32, foot: f32, edge: f32) -> f32 {
    let end = (edge + SHADE_FADE).min(1.);
    let side = SHADE_ALPHA * (1. - ((x - edge) / (end - edge)).clamp(0., 1.));
    let (solid, clear) = SHADE_FOOT;
    let under = 1. - ((foot - solid) / (clear - solid)).clamp(0., 1.);
    1. - (1. - side) * (1. - under)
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
            assert_eq!(shade_alpha(1., 1., edge), 0., "arriba a la derecha, limpia");
            assert_eq!(
                shade_alpha(1., 0., edge),
                1.,
                "abajo se funde con la página"
            );
        }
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
