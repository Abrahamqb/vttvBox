//! Ayuda de un control: la tecla o el botón del mando que lo hace, según lo último que se usó
//! (HU-55, AD-94). Son letras y formas propias, sin colores ni logotipos de los fabricantes.

use crate::input::{self, Family};
use crate::theme;
use crate::widgets::icon::{self, glyph, line_icon};
use gpui::{App, Div, Stateful, accesskit::Role, div, prelude::*, rems};

/// Botón del mando que se explica al pie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
    /// Mover el foco.
    Navigate,
    /// Elegir.
    Choose,
    /// Volver.
    Back,
}

const CROSS: &[u8] =
    line_icon!(r#"<circle cx="12" cy="12" r="11"/><path d="m8.5 8.5 7 7m0-7-7 7"/>"#);
const CIRCLE: &[u8] =
    line_icon!(r#"<circle cx="12" cy="12" r="11"/><circle cx="12" cy="12" r="4.5"/>"#);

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
    use Family::{Generic, Nintendo, PlayStation, Xbox};
    let Some(family) = pad else {
        return match button {
            Navigate => (Look::Key("↑ ↓"), "Flechas arriba y abajo"),
            Choose => (Look::Key("Enter"), "Tecla Enter"),
            Back => (Look::Key("Esc"), "Tecla Escape"),
        };
    };
    match (family, button) {
        (_, Navigate) => (Look::Dpad, "Cruceta"),
        (Xbox | Nintendo, Choose) => (Look::Round("A"), "Botón A"),
        (Xbox | Nintendo, Back) => (Look::Round("B"), "Botón B"),
        (PlayStation, Choose) => (Look::Icon(CROSS), "Botón cruz"),
        (PlayStation, Back) => (Look::Icon(CIRCLE), "Botón círculo"),
        (Generic, Choose) => (Look::Round("1"), "Botón 1"),
        (Generic, Back) => (Look::Round("2"), "Botón 2"),
    }
}

/// Pequeña y en color secundario. Con el ratón no se ve, pero conserva su hueco (CA-55.1).
pub(crate) fn help(button: Button, cx: &mut App) -> Stateful<Div> {
    let (pad, shown) = input::help_state(cx);
    let (look, name) = look(pad, button);
    let tint = theme::text_secondary();
    let drawing = match look {
        Look::Key(key) => div()
            .px_1p5()
            .rounded_sm()
            .border_1()
            .border_color(theme::border())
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

/// Los botones del mando que cambian de sección, el anterior y el siguiente, para los extremos de
/// la barra (CA-121.3). Sin mando no hay nada que enseñar.
pub(crate) fn section_help(cx: &mut App) -> Option<[Stateful<Div>; 2]> {
    let (pad, shown) = input::help_state(cx);
    let marks = match pad? {
        Family::Xbox => ["LB", "RB"],
        Family::PlayStation => ["L1", "R1"],
        Family::Nintendo => ["L", "R"],
        Family::Generic => ["5", "6"],
    };
    let names = ["Sección anterior", "Sección siguiente"];
    Some([0, 1].map(|i| {
        div()
            .id(("section-help", i))
            .debug_selector(move || format!("section-help-{i}"))
            .role(Role::Label)
            .aria_label(format!("{}: botón {}", names[i], marks[i]))
            .flex_none()
            .px_1p5()
            .rounded_sm()
            .bg(theme::surface_color())
            .border_1()
            .border_color(theme::border())
            .text_xs()
            .text_color(theme::text_secondary())
            .when(!shown, |el| el.invisible())
            .child(marks[i])
    }))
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
        for button in [Navigate, Choose, Back] {
            for (i, &one) in devices.iter().enumerate() {
                for &other in &devices[i + 1..] {
                    // Los tres mandos comparten la cruceta.
                    if button != Navigate || one.is_none() {
                        assert_ne!(look(one, button), look(other, button), "{button:?}");
                    }
                }
            }
        }
        let names = |pad| [Choose, Back].map(|b| look(pad, b).1);
        assert_eq!(
            names(Some(Family::PlayStation)),
            ["Botón cruz", "Botón círculo"]
        );
        assert_eq!(names(Some(Family::Generic)), ["Botón 1", "Botón 2"]);
        // Las mismas letras que Xbox, en otro sitio del mando.
        assert_eq!(names(Some(Family::Nintendo)), ["Botón A", "Botón B"]);
    }
}
