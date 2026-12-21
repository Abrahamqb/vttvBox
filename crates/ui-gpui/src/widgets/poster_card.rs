//! Tarjeta de póster (HU-21): imagen 2:3, nombre y «año · género». Al enfocarla con teclado o
//! mando, o al pasar el ratón, un velo uniforme muestra la sinopsis (C-1, AD-65). La usan el
//! catálogo y, después, Inicio y «Más como esta».

use crate::input::{self, Spot};
use crate::theme;
use domain::Title;
use gpui::{
    ClickEvent, Context, Div, FontWeight, Image, ObjectFit, SharedString, Stateful, Window, div,
    img, prelude::*, rems,
};
use std::sync::Arc;

/// Medidas en rem, para que el modo televisión (AD-63) las escale con la interfaz.
pub const WIDTH: f32 = 10.;
const POSTER_HEIGHT: f32 = WIDTH * 1.5;
const CAPTION_HEIGHT: f32 = 2.5;
/// Alto total: póster, pie, el relleno de 0,25 rem por lado que deja ver el anillo de foco
/// y la separación de 0,25 rem entre ambos.
pub const HEIGHT: f32 = POSTER_HEIGHT + CAPTION_HEIGHT + 0.75;

/// Nombre del grupo de pasar el ratón: los velos de todas las tarjetas lo comparten.
const GROUP: &str = "poster";

/// Lo que muestra una tarjeta. `image` es `None` mientras el póster se descarga y `focused` dice
/// si la tarjeta tiene el foco real (`input::is_focused`), que muestra la sinopsis.
pub struct Card<'a> {
    pub title: &'a Title,
    pub genre: Option<&'a str>,
    pub image: Option<Arc<Image>>,
    pub focused: bool,
}

pub fn poster_card<V: 'static>(
    id: impl Into<gpui::ElementId>,
    card: Card,
    spot: Spot,
    cx: &mut Context<V>,
    on_open: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let Card {
        title,
        genre,
        image,
        focused,
    } = card;
    let picture = match image {
        Some(image) => img(image)
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        // Marcador neutro con el nombre, nunca arte inventado (diseno.md, catálogo).
        None => div()
            .size_full()
            .p_2()
            .flex()
            .items_center()
            .justify_center()
            .text_center()
            .text_sm()
            .text_color(theme::text_secondary())
            .child(SharedString::from(title.name.clone()))
            .into_any_element(),
    };
    let veil = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .p_2()
        .overflow_hidden()
        .bg(theme::poster_veil())
        .text_xs()
        .text_color(theme::text())
        // shortcut: line_clamp de GPUI no dibuja puntos suspensivos y la sinopsis puede cortarse a media frase; la completa está en la ficha, mejorar al subir GPUI.
        .line_clamp(13)
        .child(SharedString::from(title.synopsis.clone()))
        .when(!focused, |veil| {
            veil.invisible().group_hover(GROUP, |style| style.visible())
        });
    let detail = match (title.year, genre) {
        (Some(year), Some(genre)) => format!("{year} · {genre}"),
        (Some(year), None) => year.to_string(),
        (None, Some(genre)) => genre.to_owned(),
        (None, None) => String::new(),
    };
    let card = theme::pointer(div().id(id))
        .group(GROUP)
        .w(rems(WIDTH))
        .h(rems(HEIGHT))
        .flex_none()
        .p_1()
        .flex()
        .flex_col()
        .gap_1()
        .rounded_lg()
        .child(
            div()
                .relative()
                .w_full()
                .h(rems(POSTER_HEIGHT))
                .flex_none()
                .rounded_md()
                .overflow_hidden()
                .bg(theme::surface_2())
                .child(picture)
                .child(veil),
        )
        .child(
            div()
                .h(rems(CAPTION_HEIGHT))
                .flex_none()
                .overflow_hidden()
                .child(
                    div()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(SharedString::from(title.name.clone())),
                )
                .child(
                    div()
                        .truncate()
                        .text_xs()
                        .text_color(theme::text_secondary())
                        .child(detail),
                ),
        );
    input::clickable(card, spot, cx, on_open)
}
