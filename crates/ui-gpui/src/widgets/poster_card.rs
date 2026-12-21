//! Tarjeta de póster (HU-21): imagen 2:3, nombre y «año · género». Con el foco o el puntero encima
//! solo cambia el realce; la sinopsis está en la ficha. La usan el catálogo, Inicio, Buscar y
//! «Más como esta».

use crate::input::{self, Spot};
use crate::theme;
use domain::Title;
use gpui::{
    ClickEvent, Context, Div, FontWeight, Image, ObjectFit, Rgba, SharedString, Stateful, Window,
    div, img, prelude::*, rems,
};
use std::sync::Arc;

/// Medidas en rem, para que el modo televisión (AD-63) las escale con la interfaz.
pub const WIDTH: f32 = 10.;
const POSTER_HEIGHT: f32 = WIDTH * 1.5;
const CAPTION_HEIGHT: f32 = 2.5;
/// Alto total: póster, pie, el relleno de 0,25 rem por lado que deja ver el anillo de foco
/// y la separación de 0,25 rem entre ambos.
pub const HEIGHT: f32 = POSTER_HEIGHT + CAPTION_HEIGHT + 0.75;

/// Lo que muestra una tarjeta. `image` es `None` mientras el póster se descarga y `focused` dice
/// si la tarjeta tiene el foco real (`input::is_focused`), que la realza como el puntero.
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
    captioned(id, card, theme::text_secondary(), spot, cx, on_open)
}

/// La misma tarjeta sobre la foto velada de una ficha: allí solo `text()` llega a 4,5:1 (AD-70).
pub fn poster_card_over_photo<V: 'static>(
    id: impl Into<gpui::ElementId>,
    card: Card,
    spot: Spot,
    cx: &mut Context<V>,
    on_open: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    captioned(id, card, theme::text(), spot, cx, on_open)
}

fn captioned<V: 'static>(
    id: impl Into<gpui::ElementId>,
    card: Card,
    detail_color: Rgba,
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
    let detail = match (title.year, genre) {
        (Some(year), Some(genre)) => format!("{year} · {genre}"),
        (Some(year), None) => year.to_string(),
        (None, Some(genre)) => genre.to_owned(),
        (None, None) => String::new(),
    };
    let card = theme::pointer(div().id(id))
        .when(focused, |card| card.bg(theme::hover()))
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
                .w_full()
                .h(rems(POSTER_HEIGHT))
                .flex_none()
                .rounded_md()
                .overflow_hidden()
                .bg(theme::surface_2())
                .child(picture),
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
                        .text_color(detail_color)
                        .child(detail),
                ),
        );
    input::clickable(card, spot, cx, on_open)
}
