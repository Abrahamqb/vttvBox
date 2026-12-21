//! Resaltado de los elementos activables con el ratón (CA-12.1).

use crate::theme;
use gpui::{Div, Stateful, prelude::*};

/// Puntero de mano y fondo resaltado al pasar el ratón. Un elemento ya seleccionado que
/// quiere conservar su color no lo usa.
pub fn pointer(el: Stateful<Div>) -> Stateful<Div> {
    el.cursor_pointer().hover(|el| el.bg(theme::hover()))
}
