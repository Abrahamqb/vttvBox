use crate::theme;
use crate::widgets::icon::{self, glyph};
use gpui::{
    SharedString,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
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
                .child(glyph(icon::CHECK, theme::text()))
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
        .py_1()
        .rounded_md()
        .bg(if selected {
            theme::selection_fill()
        } else {
            theme::surface_color()
        })
        .border_1()
        .border_color(if selected {
            theme::accent()
        } else {
            theme::surface_color()
        })
        .cursor_pointer()
        // La fila en uso conserva su color aunque el puntero esté encima.
        .when(!selected, |row| row.hover(|row| row.bg(theme::hover())))
        .text_sm()
}
