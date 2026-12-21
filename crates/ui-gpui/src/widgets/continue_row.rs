//! Fila de títulos con avance, para Inicio y Mi biblioteca.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::{button::button, row::scroll_row};
use application::ProgressEntry;
use gpui::{Context, Div, FontWeight, ScrollHandle, Window, div, prelude::*, px, relative, rems};

pub(crate) type EntryAction<V> = fn(&mut V, ProgressEntry, &mut Window, &mut Context<V>);

pub(crate) fn row<V: 'static>(
    entries: &[ProgressEntry],
    scroll: &ScrollHandle,
    cx: &mut Context<V>,
    resume: EntryAction<V>,
    remove: EntryAction<V>,
) -> Option<Div> {
    if entries.is_empty() {
        return None;
    }
    let cards = entries.iter().enumerate().map(|(index, entry)| {
        let key = format!("continue/{index}");
        let chosen = entry.clone();
        let card = input::clickable(
            theme::pointer(div().id(("resume", index)))
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(theme::surface_color())
                .border_1()
                .border_color(theme::border())
                .child(
                    div()
                        .min_h(rems(3.))
                        .line_clamp(2)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title(entry)),
                )
                .children(bar(entry))
                .child(
                    div()
                        .text_sm()
                        .text_color(theme::text_secondary())
                        .child(format!("▶ Continuar · {}", elapsed(entry.position_secs))),
                ),
            Spot::new(key.clone()).in_list(scroll, index),
            cx,
            move |view, _, window, cx| resume(view, chosen.clone(), window, cx),
        );
        let chosen = entry.clone();
        let remove = input::clickable(
            button(("remove", index), "Quitar", theme::surface_2()).text_sm(),
            Spot::new(format!("{key}/remove")).in_list(scroll, index),
            cx,
            move |view, _, window, cx| remove(view, chosen.clone(), window, cx),
        );
        div()
            .w(rems(15.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_2()
            .items_start()
            .child(card.w_full())
            .child(remove)
            .into_any_element()
    });
    Some(
        div()
            .debug_selector(|| "continue-row".into())
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Continuar viendo"),
            )
            .child(scroll_row("continue-row", scroll, cards)),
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
                    .bg(theme::accent()),
            ),
    )
}

fn elapsed(position: f64) -> String {
    let seconds = position as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
