//! Botones de la interfaz.

use crate::theme;
use gpui::{Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, px, svg};

/// Aire transparente alrededor de un botón en píldora: el anillo de foco de `input` se pinta por
/// dentro del elemento y en color de texto, así que sin él caería sobre el marfil y no se vería
/// (diseno.md: contorno de 3 px con 2 px de separación). Quien alinee el botón con un texto lo
/// compensa con un margen negativo de este tamaño.
pub(crate) const RING_ROOM: f32 = 5.;

const GROUP: &str = "pill";

/// Triángulo de reproducir, pintado como máscara con el color del texto.
const PLAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="white"><path d="M6 3l15 9-15 9z"/></svg>"#;

/// Acción principal: píldora marfil con texto oscuro e icono de reproducir. Se envuelve en
/// `input::clickable` como cualquier botón.
pub(crate) fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    ringed(
        id,
        face()
            .px_8()
            .gap_3()
            .bg(theme::ivory())
            .text_color(theme::on_ivory())
            .group_hover(GROUP, |style| style.bg(theme::ivory_hover()))
            .child(svg().data(PLAY).size_5().text_color(theme::on_ivory()))
            .child(label.into()),
    )
}

/// Acción secundaria de cristal: píldora, o círculo si la etiqueta es un solo signo («+»).
pub(crate) fn glass_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    let round = label.chars().count() == 1;
    ringed(
        id,
        face()
            .map(|face| {
                if round {
                    face.w_12().text_2xl()
                } else {
                    face.px_6()
                }
            })
            .bg(theme::video_glass())
            .border_1()
            .border_color(theme::glass_border())
            .text_color(theme::text())
            .group_hover(GROUP, |style| style.bg(theme::hover()))
            .child(label),
    )
}

/// Lo que se ve de un botón en píldora, de 48 px de alto (en rem: crece en televisión).
fn face() -> Div {
    div()
        .h_12()
        .text_lg()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .font_weight(FontWeight::SEMIBOLD)
}

/// Elemento enfocable de un botón en píldora: `face` más el aire del anillo.
fn ringed(id: impl Into<ElementId>, face: Div) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .p(px(RING_ROOM))
        .rounded_full()
        .cursor_pointer()
        .group(GROUP)
        .child(face)
}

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
