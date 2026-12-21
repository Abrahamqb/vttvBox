//! Barra superior del modo televisión (HU-10): cinco destinos con su nombre en texto, el activo
//! con relleno sólido, y el avatar al final. Sin Configuración propia: se llega desde el avatar (C-4).

use super::{Destination, avatar};
use crate::input::{self, Spot};
use crate::theme;
use domain::Profile;
use gpui::{ClickEvent, Context, Div, Window, div, prelude::*};

/// Orden de la barra (CA-10.2). «Mi lista» es la Biblioteca.
pub const DESTINATIONS: [Destination; 5] = [
    Destination::Home,
    Destination::Movies,
    Destination::Series,
    Destination::Library,
    Destination::Search,
];

fn label(destination: Destination) -> &'static str {
    match destination {
        Destination::Library => "Mi lista",
        other => other.label(),
    }
}

pub fn topbar<V: 'static>(
    active: Destination,
    profile: &Profile,
    cx: &mut Context<V>,
    select: impl Fn(&mut V, Destination, &mut Window, &mut Context<V>) + Clone + 'static,
    on_avatar: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let items = DESTINATIONS.map(|destination| {
        let on = destination == active;
        let item = div()
            .id(destination.key())
            .px_4()
            .py_2()
            .rounded_full()
            .text_lg()
            .when(on, |el| el.bg(theme::accent()).text_color(theme::bg()))
            .child(label(destination));
        // El activo conserva su relleno al pasar el ratón.
        let item = if on { item } else { theme::pointer(item) };
        let select = select.clone();
        input::clickable(
            item,
            Spot::new(format!("shell/{}", destination.key())),
            cx,
            move |this, _: &ClickEvent, window, cx| select(this, destination, window, cx),
        )
    });
    div()
        .flex()
        .items_center()
        .gap_4()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .p_1()
                .rounded_full()
                .bg(theme::surface_color())
                .border_1()
                .border_color(theme::border())
                .children(items),
        )
        .child(avatar(profile, cx, on_avatar))
}
