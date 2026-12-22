//! Ayuda de un control: la tecla o el botón del mando que lo hace, según lo último que se usó
//! (HU-55, AD-94). Son letras y formas propias, sin colores ni logotipos de los fabricantes.

use crate::input::{self, Family};
use crate::theme;
use crate::widgets::icon::{self, glyph, lucide};
use gpui::{App, Div, Rgba, Stateful, accesskit::Role, div, prelude::*, rems};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
    Navigate,
    Choose,
    Pause,
    Rewind,
    Forward,
    Back,
    Tracks,
    Mute,
    Fullscreen,
}

const CROSS: &[u8] = lucide!(r#"<circle cx="12" cy="12" r="11"/><path d="m8.5 8.5 7 7m0-7-7 7"/>"#);
const CIRCLE: &[u8] =
    lucide!(r#"<circle cx="12" cy="12" r="11"/><circle cx="12" cy="12" r="4.5"/>"#);
const SQUARE: &[u8] =
    lucide!(r#"<circle cx="12" cy="12" r="11"/><rect x="8" y="8" width="8" height="8"/>"#);
const TRIANGLE: &[u8] =
    lucide!(r#"<circle cx="12" cy="12" r="11"/><path d="M12 6.5 17.2 15.5H6.8z"/>"#);
/// Menú de Xbox y Options de PlayStation: tres líneas en un marco.
const MENU: &[u8] = lucide!(
    r#"<rect x="2" y="3" width="20" height="18" rx="4"/><path d="M7 8h10M7 12h10M7 16h10"/>"#
);

#[derive(Debug, PartialEq)]
enum Look {
    Key(&'static str),
    /// Letra o número dentro de un círculo fino.
    Round(&'static str),
    Icon(&'static [u8]),
    Dpad,
}

/// Cómo se dibuja y cómo lo dice un lector de pantalla.
fn look(pad: Option<Family>, button: Button) -> (Look, &'static str) {
    use Button::*;
    use Family::{Generic, PlayStation, Xbox};
    let Some(family) = pad else {
        return match button {
            Navigate => (Look::Key("↑ ↓"), "Flechas arriba y abajo"),
            Choose => (Look::Key("Enter"), "Tecla Enter"),
            Pause => (Look::Key("Espacio"), "Tecla Espacio"),
            Rewind => (Look::Key("←"), "Flecha izquierda"),
            Forward => (Look::Key("→"), "Flecha derecha"),
            Back => (Look::Key("Esc"), "Tecla Escape"),
            Tracks => (Look::Key("T"), "Tecla T"),
            Mute => (Look::Key("M"), "Tecla M"),
            Fullscreen => (Look::Key("F"), "Tecla F"),
        };
    };
    match (family, button) {
        (_, Navigate) => (Look::Dpad, "Cruceta"),
        (_, Rewind) => (Look::Icon(icon::ARROW_LEFT), "Cruceta izquierda"),
        (_, Forward) => (Look::Icon(icon::ARROW_RIGHT), "Cruceta derecha"),
        (Xbox, Choose | Pause) => (Look::Round("A"), "Botón A"),
        (Xbox, Back) => (Look::Round("B"), "Botón B"),
        (Xbox, Tracks) => (Look::Round("X"), "Botón X"),
        (Xbox, Mute) => (Look::Round("Y"), "Botón Y"),
        (Xbox, Fullscreen) => (Look::Icon(MENU), "Botón Menú"),
        (PlayStation, Choose | Pause) => (Look::Icon(CROSS), "Botón cruz"),
        (PlayStation, Back) => (Look::Icon(CIRCLE), "Botón círculo"),
        (PlayStation, Tracks) => (Look::Icon(SQUARE), "Botón cuadrado"),
        (PlayStation, Mute) => (Look::Icon(TRIANGLE), "Botón triángulo"),
        (PlayStation, Fullscreen) => (Look::Icon(MENU), "Botón Options"),
        (Generic, Choose | Pause) => (Look::Round("1"), "Botón 1"),
        (Generic, Back) => (Look::Round("2"), "Botón 2"),
        (Generic, Tracks) => (Look::Round("3"), "Botón 3"),
        (Generic, Mute) => (Look::Round("4"), "Botón 4"),
        (Generic, Fullscreen) => (Look::Round("8"), "Botón 8"),
    }
}

/// Pequeña, en color secundario sobre un panel y en el principal sobre el vídeo, donde el
/// secundario no llega a 4,5:1. Con el ratón no se ve, pero conserva su hueco (CA-55.1).
pub(crate) fn help(button: Button, tint: Rgba, cx: &mut App) -> Stateful<Div> {
    let (pad, shown) = input::help_state(cx);
    let (look, name) = look(pad, button);
    // Sobre el vídeo el borde de una tecla se pierde: allí va con el color del texto.
    let frame = if tint == theme::text() {
        tint
    } else {
        theme::border()
    };
    let drawing = match look {
        Look::Key(key) => div()
            .px_1p5()
            .rounded_sm()
            .border_1()
            .border_color(frame)
            .child(key),
        Look::Round(mark) => div()
            .size(rems(1.25))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(tint)
            .child(mark),
        Look::Icon(data) => div().child(glyph(data, tint)),
        Look::Dpad => div()
            .flex()
            .child(glyph(icon::ARROW_UP, tint).size_4())
            .child(glyph(icon::ARROW_DOWN, tint).size_4()),
    };
    div()
        .id(("help", button as usize))
        .debug_selector(move || format!("help-{button:?}"))
        .role(Role::Label)
        .aria_label(name)
        .flex_none()
        .text_xs()
        .text_color(tint)
        .whitespace_nowrap()
        .when(!shown, |el| el.invisible())
        .child(drawing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::*;

    #[test]
    fn every_device_shows_its_own_button_for_the_same_action() {
        let devices = [
            None,
            Some(Family::Xbox),
            Some(Family::PlayStation),
            Some(Family::Generic),
        ];
        for button in [
            Navigate, Choose, Pause, Rewind, Forward, Back, Tracks, Mute, Fullscreen,
        ] {
            for (i, &one) in devices.iter().enumerate() {
                for &other in &devices[i + 1..] {
                    // Los tres mandos comparten la cruceta.
                    if !matches!(button, Navigate | Rewind | Forward) || one.is_none() {
                        assert_ne!(look(one, button), look(other, button), "{button:?}");
                    }
                }
            }
        }
        let names = |pad| [Choose, Back, Tracks, Mute, Fullscreen].map(|b| look(pad, b).1);
        assert_eq!(
            names(Some(Family::PlayStation)),
            [
                "Botón cruz",
                "Botón círculo",
                "Botón cuadrado",
                "Botón triángulo",
                "Botón Options"
            ]
        );
        assert_eq!(
            names(Some(Family::Generic)),
            ["Botón 1", "Botón 2", "Botón 3", "Botón 4", "Botón 8"]
        );
    }
}
