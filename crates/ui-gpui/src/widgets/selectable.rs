use crate::theme;
use crate::widgets::button::RING_ROOM;
use crate::widgets::icon::{self, glyph};
use gpui::{
    FontFeatures, Rems, Rgba, SharedString,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
    px, rems,
};

/// Fila elegible con la marca de selección delante (CA-19.2): la elegida no depende solo del
/// color. Con `reserve`, las no elegidas guardan su hueco.
pub fn marked(
    id: impl Into<gpui::ElementId>,
    label: String,
    selected: bool,
    reserve: bool,
) -> gpui::Stateful<gpui::Div> {
    let mark = (selected || reserve).then(|| {
        div().size_5().flex_none().children(selected.then(|| {
            div()
                .debug_selector(|| "check".into())
                .child(glyph(icon::CHECK, theme::ivory()))
        }))
    });
    frame(id, selected)
        .flex()
        .items_center()
        .gap_2()
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .children(mark)
        .child(SharedString::from(label))
}

const CHIP: &str = "chip";

/// Filtro o pestaña de una fila: el elegido va en marfil, que se distingue por luminosidad y no
/// solo por el tono, y no cambia de ancho (CA-19.2). El aire de alrededor es el del anillo de
/// foco, que sobre el marfil no se vería; quien lo alinee lo compensa con `RING_ROOM`.
pub fn chip(
    id: impl Into<gpui::ElementId>,
    label: String,
    selected: bool,
) -> gpui::Stateful<gpui::Div> {
    padded_chip(id, label, None, selected, rems(1.), theme::surface_color())
}

/// `chip` sobre un panel, que necesita otro fondo para no parecer texto suelto, con su cuenta.
pub fn tab_chip(
    id: impl Into<gpui::ElementId>,
    label: String,
    count: Option<usize>,
    selected: bool,
) -> gpui::Stateful<gpui::Div> {
    padded_chip(id, label, count, selected, rems(0.875), theme::surface_2())
}

/// `chip` con menos relleno a los lados, para que una fila de cuatro quepa en un diálogo.
pub fn narrow_chip(
    id: impl Into<gpui::ElementId>,
    label: String,
    selected: bool,
) -> gpui::Stateful<gpui::Div> {
    padded_chip(
        id,
        label,
        None,
        selected,
        rems(0.375),
        theme::surface_color(),
    )
}

fn padded_chip(
    id: impl Into<gpui::ElementId>,
    label: String,
    count: Option<usize>,
    selected: bool,
    side: Rems,
    fill: Rgba,
) -> gpui::Stateful<gpui::Div> {
    // Cifras de ancho fijo: la ficha no cambia de ancho al contar.
    let tint = if selected {
        Rgba {
            a: 0.7,
            ..theme::on_ivory()
        }
    } else {
        theme::text_secondary()
    };
    let spoken = count.map_or_else(|| label.clone(), |count| format!("{label}, {count}"));
    let count = count.map(|count| {
        div()
            .text_color(tint)
            .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
            .child(count.to_string())
    });
    let face = div()
        .flex_1()
        .flex()
        .justify_center()
        .gap_1p5()
        .whitespace_nowrap()
        .px(side)
        .py_2()
        .rounded_full()
        .map(|face| {
            if selected {
                face.debug_selector(|| "chip-on".into())
                    .bg(theme::ivory())
                    .text_color(theme::on_ivory())
            } else {
                face.bg(fill)
                    .group_hover(CHIP, |face| face.bg(theme::hover()))
            }
        })
        .child(SharedString::from(label))
        .children(count);
    div()
        .id(id)
        .flex()
        .p(px(RING_ROOM))
        .rounded_full()
        .group(CHIP)
        .cursor_pointer()
        .text_sm()
        .role(Role::Button)
        .aria_label(spoken)
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .child(face)
}

/// Fila elegible de una lista: resaltada si es la que está en uso.
pub fn selectable(
    id: impl Into<gpui::ElementId>,
    label: String,
    selected: bool,
) -> gpui::Stateful<gpui::Div> {
    frame(id, selected).child(SharedString::from(label))
}

fn frame(id: impl Into<gpui::ElementId>, selected: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2()
        .py_1p5()
        .rounded_md()
        // Una fila de lista elegida va en gris claro con su texto y su marca en marfil: el relleno
        // marfil taparía la línea de foco (AD-118).
        .bg(if selected {
            theme::hover()
        } else {
            theme::surface_color()
        })
        .border_1()
        .border_color(if selected {
            Rgba {
                a: 0.4,
                ..theme::ivory()
            }
        } else {
            theme::surface_color()
        })
        .when(selected, |row| row.text_color(theme::ivory()))
        .cursor_pointer()
        // La fila en uso conserva su color aunque el puntero esté encima.
        .when(!selected, |row| row.hover(|row| row.bg(theme::hover())))
        .text_sm()
}
