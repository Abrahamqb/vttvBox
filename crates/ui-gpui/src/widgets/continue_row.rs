//! Fila de títulos con avance.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::{button::button, row::scroll_row};
use application::ProgressEntry;
use gpui::{
    Context, Div, FontWeight, Image, ObjectFit, Rems, ScrollHandle, Window, div, img, prelude::*,
    px, relative, rems,
};
use std::sync::Arc;

pub(crate) type EntryAction<V> = fn(&mut V, ProgressEntry, &mut Window, &mut Context<V>);

/// Imagen apaisada de una entrada, si ya se tiene.
pub(crate) type ArtOf<'a> = &'a dyn Fn(&ProgressEntry) -> Option<Arc<Image>>;

pub(crate) fn row<V: 'static>(
    entries: &[ProgressEntry],
    scroll: &ScrollHandle,
    art: ArtOf,
    width: Rems,
    cx: &mut Context<V>,
    resume: EntryAction<V>,
    remove: EntryAction<V>,
) -> Option<Div> {
    if entries.is_empty() {
        return None;
    }
    let cards =
        entries.iter().enumerate().map(|(index, entry)| {
            let key = format!("continue/{index}");
            let chosen = entry.clone();
            let picture = match art(entry) {
                Some(image) => img(image)
                    .size_full()
                    .rounded_md()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                // Marcador neutro con el nombre, nunca arte inventado (diseno.md, catálogo).
                None => div()
                    .size_full()
                    .p_3()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_center()
                    .text_color(theme::text_secondary())
                    .child(entry.title.name.clone())
                    .into_any_element(),
            };
            let face = div()
                .relative()
                .w_full()
                .h(rems(width.0 * 9. / 16.))
                .rounded_md()
                .overflow_hidden()
                .bg(theme::surface_2())
                .child(picture)
                .children(
                    bar(entry).map(|bar| div().absolute().left_3().right_3().bottom_2().child(bar)),
                );
            let card = input::clickable(
                theme::pointer(div().id(("resume", index)))
                    .w_full()
                    .p_1()
                    .rounded_lg()
                    .child(face),
                Spot::new(key.clone()).in_list(scroll, index),
                cx,
                move |view, _, window, cx| resume(view, chosen.clone(), window, cx),
            );
            let chosen = entry.clone();
            let remove = input::clickable(
                button(("remove", index), "Quitar", theme::bg())
                    .text_xs()
                    .text_color(theme::text_secondary()),
                Spot::new(format!("{key}/remove")).in_list(scroll, index),
                cx,
                move |view, _, window, cx| remove(view, chosen.clone(), window, cx),
            );
            div()
                .w(rems(width.0 + 0.5))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(card)
                .child(
                    div()
                        .px_1()
                        .flex()
                        .items_start()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title(entry)),
                                )
                                .child(div().text_xs().text_color(theme::text_secondary()).child(
                                    format!("Continuar · {}", elapsed(entry.position_secs)),
                                )),
                        )
                        .child(remove),
                )
                .into_any_element()
        });
    Some(
        div()
            .debug_selector(|| "continue-row".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Continuar viendo"),
            )
            // El relleno de la tarjeta queda fuera: la imagen se alinea con el título.
            .child(
                div()
                    .ml(rems(-0.25))
                    .child(scroll_row("continue-row", scroll, cards)),
            ),
    )
}
pub(crate) fn title(entry: &ProgressEntry) -> String {
    match (entry.season, entry.episode) {
        (Some(season), Some(episode)) => format!("{} · T{season} E{episode}", entry.title.name),
        _ => entry.title.name.clone(),
    }
}

pub(crate) fn bar(entry: &ProgressEntry) -> Option<Div> {
    let duration = entry.duration_secs?;
    let fraction = (entry.position_secs / duration).clamp(0., 1.) as f32;
    Some(
        div()
            .debug_selector(|| "progress-bar".into())
            .w_full()
            .h(px(4.))
            .rounded_full()
            .bg(theme::border())
            .child(
                div()
                    .w(relative(fraction))
                    .h_full()
                    .rounded_full()
                    .bg(theme::ivory()),
            ),
    )
}

fn elapsed(position: f64) -> String {
    let seconds = position as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
