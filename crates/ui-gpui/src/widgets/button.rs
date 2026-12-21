//! Botones de la interfaz.

use crate::theme;
use gpui::div;
use gpui::prelude::*;

pub(crate) fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    color: gpui::Rgba,
) -> gpui::Stateful<gpui::Div> {
    theme::pointer(plain_button(id, label, color))
}

/// Botón sin puntero ni resaltado: el aspecto de uno que no se puede pulsar.
pub(crate) fn plain_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    color: gpui::Rgba,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(color)
        .border_1()
        .border_color(theme::border())
        .child(label.into())
}
