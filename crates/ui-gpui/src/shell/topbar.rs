//! Barra superior del modo televisión (HU-10): cinco destinos con su nombre en texto, el activo
//! con relleno sólido, y el avatar al final. Sin Configuración propia: se llega desde el avatar (C-4).

use super::{Destination, avatar};
use crate::theme;
use crate::widgets::button::RING_ROOM;
use domain::Profile;
use gpui::{ClickEvent, Context, Div, Window, div, prelude::*, px};

/// Orden de la barra (CA-10.2). «Biblioteca» es la Biblioteca.
pub const DESTINATIONS: [Destination; 5] = [
    Destination::Home,
    Destination::Movies,
    Destination::Series,
    Destination::Library,
    Destination::Search,
];

fn label(destination: Destination) -> &'static str {
    match destination {
        Destination::Library => "Biblioteca",
        other => other.label(),
    }
}

const GROUP: &str = "topbar-item";

pub fn topbar<V: 'static>(
    active: Destination,
    profile: &Profile,
    cx: &mut Context<V>,
    select: impl Fn(&mut V, Destination, &mut Window, &mut Context<V>) + Clone + 'static,
    on_avatar: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let items = DESTINATIONS.map(|destination| {
        let on = destination == active;
        // El activo es una píldora marfil, como en la lateral; el aire de alrededor es el del
        // anillo de foco, que sobre el marfil no se vería.
        let face = div()
            .px_4()
            .py_1()
            .rounded_full()
            .map(|face| {
                if on {
                    face.bg(theme::ivory()).text_color(theme::on_ivory())
                } else {
                    face.group_hover(GROUP, |style| style.bg(theme::hover()))
                }
            })
            .child(label(destination));
        let item = div()
            .id(destination.key())
            .p(px(RING_ROOM))
            .rounded_full()
            .group(GROUP)
            .when(!on, |item| item.cursor_pointer())
            .text_lg()
            .child(face);
        super::nav_item(
            destination,
            label(destination),
            item,
            on,
            cx,
            select.clone(),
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
                .rounded_full()
                .bg(theme::surface_color())
                .border_1()
                .border_color(theme::border())
                .children(items),
        )
        .child(avatar(profile, cx, on_avatar))
}
