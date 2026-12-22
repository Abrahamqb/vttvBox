use crate::theme;
use gpui::{SharedString, div, prelude::*};

/// Fila elegible de una lista: resaltada si es la que está en uso.
pub fn selectable(
    id: impl Into<gpui::ElementId>,
    label: String,
    selected: bool,
) -> gpui::Stateful<gpui::Div> {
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
        .child(SharedString::from(label))
}
