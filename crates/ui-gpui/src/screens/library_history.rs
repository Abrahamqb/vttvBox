//! Historial de visualización del perfil activo.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::icon_button;
use crate::widgets::continue_row;
use crate::widgets::icon;
use application::ProgressEntry;
use chrono::{DateTime, Local};
use gpui::{Context, Div, FontWeight, ScrollHandle, div, prelude::*};

pub(crate) fn history<V: 'static>(
    entries: &[ProgressEntry],
    scroll: &ScrollHandle,
    cx: &mut Context<V>,
    replay: continue_row::EntryAction<V>,
    remove: continue_row::EntryAction<V>,
) -> gpui::Stateful<Div> {
    div()
        .id("library-history")
        .track_scroll(scroll)
        .overflow_y_scroll()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2()
        .when(entries.is_empty(), |list| {
            list.child(
                div()
                    .debug_selector(|| "history-empty".into())
                    .text_color(theme::text_secondary())
                    .child("Aquí verás lo que termines de ver."),
            )
        })
        .children(entries.iter().enumerate().map(|(index, entry)| {
            let date = DateTime::from_timestamp_millis(entry.updated_at_ms)
                .map(|date| {
                    date.with_timezone(&Local)
                        .format("%d/%m/%Y · %H:%M")
                        .to_string()
                })
                .unwrap_or_default();
            let key = format!("history/{index}");
            let chosen = entry.clone();
            let action = if entry.is_watched() {
                "Ver de nuevo"
            } else {
                "Continuar"
            };
            let title = input::clickable(
                theme::pointer(div().id(("history-entry", index)))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(format!("{action}: {}, {date}", continue_row::title(entry)))
                    .flex_1()
                    .min_w_0()
                    .rounded_md()
                    .p_2()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(continue_row::title(entry)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme::text_secondary())
                            .child(date),
                    )
                    .child(div().text_sm().text_color(theme::accent()).child(action)),
                Spot::new(key.clone()).in_list(scroll, index),
                cx,
                move |view, _, window, cx| replay(view, chosen.clone(), window, cx),
            );
            let chosen = entry.clone();
            let remove = input::clickable(
                icon_button(
                    ("history-remove", index),
                    icon::TRASH,
                    format!("Quitar {} del historial", continue_row::title(entry)),
                    Some(&format!("{key}/remove")),
                    theme::text(),
                ),
                Spot::new(format!("{key}/remove")).in_list(scroll, index),
                cx,
                move |view, _, window, cx| remove(view, chosen.clone(), window, cx),
            );
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .rounded_md()
                .p_1()
                .pr_3()
                .bg(theme::surface_color())
                .border_1()
                .border_color(theme::border())
                .child(title)
                .child(remove)
        }))
}
