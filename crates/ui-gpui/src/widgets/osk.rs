//! Teclado en pantalla (HU-22, CA-22.2): letras de la A a la Z y la Ñ, «123», Espacio y Borrar.
//! Cada tecla es un elemento enfocable, así que las flechas, el ratón y el mando lo recorren
//! igual que el resto de la interfaz.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::named;
use crate::widgets::icon::{self, glyph};
use gpui::{ClickEvent, Context, Div, SharedString, Window, div, prelude::*, rems};

/// Tecla del teclado en pantalla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Un carácter.
    Char(char),
    /// El espacio.
    Space,
    /// Borrar la última letra.
    Backspace,
    /// Alterna entre letras y números.
    Layout,
}

/// Ancho del teclado (rem): nueve teclas, sus separaciones y el aire del marco.
pub const WIDTH: f32 = 25.75;
const LETTERS: [&str; 3] = ["ABCDEFGHI", "JKLMNÑOPQ", "RSTUVWXYZ"];
const DIGITS: [&str; 2] = ["12345", "67890"];

/// `digits` elige la disposición activa. `on_key` recibe cada tecla por clic, Enter o mando.
pub fn osk<V: 'static>(
    digits: bool,
    cx: &mut Context<V>,
    on_key: impl Fn(&mut V, Key, &mut Window, &mut Context<V>) + Clone + 'static,
) -> Div {
    let mut key = |name: &str, label: &str, wide: bool, key: Key| {
        let on_key = on_key.clone();
        let cap = div()
            .id(SharedString::from(format!("osk-{name}")))
            .h(rems(2.5))
            .when(wide, |cap| cap.flex_1().px_3())
            .when(!wide, |cap| cap.w(rems(2.5)))
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .bg(theme::surface_2());
        let spot = format!("osk/{name}");
        let cap = if key == Key::Backspace {
            let cap = cap.child(glyph(icon::BACKSPACE, theme::text()));
            named(cap, label.to_owned(), Some(&spot))
        } else {
            cap.role(gpui::accesskit::Role::Button)
                .aria_label(SharedString::from(label.to_owned()))
                .child(SharedString::from(label.to_owned()))
        };
        input::clickable(
            theme::pointer(cap),
            Spot::new(spot),
            cx,
            move |this, _: &ClickEvent, window, cx| on_key(this, key, window, cx),
        )
    };
    let rows = if digits { &DIGITS[..] } else { &LETTERS[..] };
    let letters: Vec<Div> = rows
        .iter()
        .map(|row| {
            div().flex().gap_1().children(row.chars().map(|c| {
                key(&c.to_string(), &c.to_string(), false, Key::Char(c)).into_any_element()
            }))
        })
        .collect();
    let layout_label = if digits { "ABC" } else { "123" };
    let bottom = div()
        .flex()
        .gap_1()
        .child(key("layout", layout_label, true, Key::Layout))
        .child(key("space", "Espacio", true, Key::Space))
        .child(key("backspace", "Borrar", true, Key::Backspace));
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .rounded_md()
        .bg(theme::surface_color())
        .border_1()
        .border_color(theme::border())
        .children(letters)
        .child(bottom)
}
