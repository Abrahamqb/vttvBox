//! Tokens visuales (diseno.md, AD-38 y AD-42). Fondos sólidos y neutros, sin degradados.
//! Solo se declara lo que alguien usa; los valores aún sin consumidor (radios, escala de 4 px,
//! cristal) viven en diseno.md y AD-42, y cada historia los añade cuando los necesite.

use gpui::{Div, Rgba, Stateful, prelude::*, rgb, rgba};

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
/// Velo uniforme local detrás del texto que se pone sobre la foto de fondo de una ficha
/// (CA-14.3, AD-38). Su opacidad se calcula contra el peor fondo: una foto blanca.
pub fn backdrop_veil() -> Rgba {
    rgba(0x111315E6)
}
/// Velo negro uniforme sobre toda la foto de una ficha (AD-70): la opacidad mínima con la que
/// `text()` llega a 4,5:1 si la foto es blanca. Sobre él no va texto secundario.
pub fn photo_veil() -> Rgba {
    rgba(0x00000090)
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

    #[test]
    fn the_photo_veil_is_the_lightest_one_that_keeps_text_at_4_5_over_white() {
        let over_white = |alpha: f32| {
            let v = 1. - alpha;
            contrast(
                text(),
                Rgba {
                    r: v,
                    g: v,
                    b: v,
                    a: 1.,
                },
            )
        };
        let veil = photo_veil();
        assert_eq!((veil.r, veil.g, veil.b), (0., 0., 0.), "velo negro");
        assert!(over_white(veil.a) >= 4.5, "{:.2}:1", over_white(veil.a));
        assert!(over_white(veil.a - 1. / 255.) < 4.5, "sobra opacidad");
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

    #[test]
    fn backdrop_text_reaches_4_5_over_a_white_photo() {
        let veil = backdrop_veil();
        let over_white = Rgba {
            r: veil.r * veil.a + 1. - veil.a,
            g: veil.g * veil.a + 1. - veil.a,
            b: veil.b * veil.a + 1. - veil.a,
            a: 1.,
        };
        for (name, fg) in [("principal", text()), ("secundario", text_secondary())] {
            let ratio = contrast(fg, over_white);
            assert!(
                ratio >= 4.5,
                "texto {name} sobre el velo y una foto blanca: {ratio:.2}:1 < 4,5:1"
            );
        }
    }
}
