//! Tokens visuales (diseno.md, AD-38 y AD-42). Fondos sólidos y neutros, sin degradados.
//! Los tokens aún sin consumidor los usan las historias siguientes.
#![allow(dead_code)]

use gpui::{Div, Pixels, Rgba, div, prelude::*, px, rgb, rgba};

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
pub fn border() -> Rgba {
    rgb(0x3A4045)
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
pub fn success() -> Rgba {
    rgb(0x8BD5A5)
}
/// Relleno de la selección; va con borde de acento (`selected`).
pub fn selection_fill() -> Rgba {
    rgb(0x293746)
}

// Radios.
pub const RADIUS_CONTROL: Pixels = px(6.);
pub const RADIUS_CARD: Pixels = px(10.);
pub const RADIUS_DIALOG: Pixels = px(12.);

// Escala de 4 px.
pub const SPACING: [f32; 8] = [4., 8., 12., 16., 24., 32., 48., 64.];

/// Superficie opaca con borde de 1 px.
pub fn surface() -> Div {
    div()
        .bg(surface_color())
        .border_1()
        .border_color(border())
        .rounded(RADIUS_CONTROL)
}

/// Velo negro uniforme al 58 % para texto sobre una imagen real. Local, nunca de pantalla entera.
pub fn veil() -> Div {
    div().bg(rgba(0x0000_0094))
}

/// Cristal `#111315` al 72 %, sin desenfoque (AD-42). Solo para paneles flotantes y
/// controles sobre vídeo.
pub fn glass() -> Div {
    div()
        .bg(rgba(0x1113_15B8))
        .border_1()
        .border_color(border())
}

/// Elemento seleccionado: relleno sólido y borde de acento, sin depender solo del color.
pub fn selected(el: Div) -> Div {
    el.bg(selection_fill()).border_1().border_color(accent())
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
        for fg in [text(), text_secondary()] {
            for surface in [bg(), surface_color(), surface_2(), selection_fill()] {
                assert!(contrast(fg, surface) >= 4.5);
            }
        }
    }

    #[test]
    fn spacing_is_a_4px_scale() {
        assert!(SPACING.iter().all(|s| s % 4. == 0.));
    }
}
