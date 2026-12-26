//! Fila de títulos con avance.

use crate::input::{self, Spot};
use crate::screens::movie::runtime;
use crate::theme;
use crate::widgets::poster_card::Picture;
use crate::widgets::{
    button::{RING_ROOM, icon_button},
    icon,
    row::scroll_row,
    skeleton,
};
use application::ProgressEntry;
use gpui::SharedString;
use gpui::{
    AnyElement, Context, Div, FontWeight, ObjectFit, Rems, Rgba, ScrollHandle, Window, div, img,
    linear_color_stop, linear_gradient, prelude::*, px, relative, rems,
};

/// Acción sobre una entrada de «Continuar viendo».
pub(crate) type EntryAction<V> = fn(&mut V, ProgressEntry, &mut Window, &mut Context<V>);

/// Imagen apaisada de una entrada.
pub(crate) type ArtOf<'a> = &'a dyn Fn(&ProgressEntry) -> Picture;

/// Fila «Continuar viendo», con una tarjeta por entrada y las acciones de seguir y quitar.
pub(crate) fn row<V: 'static>(
    entries: &[ProgressEntry],
    scroll: &ScrollHandle,
    art: ArtOf,
    width: Rems,
    window: &Window,
    cx: &mut Context<V>,
    (resume, remove): (EntryAction<V>, EntryAction<V>),
) -> Option<Div> {
    if entries.is_empty() {
        return None;
    }
    let cards =
        entries.iter().enumerate().map(|(index, entry)| {
            let art = art(entry);
            // Un bloque late sobre el fondo de la página, no sobre otra caja opaca.
            let pending = matches!(art, Picture::Pending);
            let key = format!("continue/{index}");
            let chosen = entry.clone();
            let picture = match art {
                Picture::Ready(image) => img(image)
                    .size_full()
                    .rounded_md()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                Picture::Pending => skeleton::block().size_full().into_any_element(),
                // Marcador neutro con el nombre, nunca arte inventado (diseno.md, catálogo).
                Picture::Missing => div()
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
                .when(!pending, |face| face.bg(theme::surface_2()))
                .child(picture)
                // La barra se lee también sobre una foto clara.
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(rems(3.))
                        .rounded_b_md()
                        .bg(linear_gradient(
                            0.,
                            linear_color_stop(
                                Rgba {
                                    a: 0.8,
                                    ..theme::bg()
                                },
                                0.,
                            ),
                            linear_color_stop(
                                Rgba {
                                    a: 0.,
                                    ..theme::bg()
                                },
                                1.,
                            ),
                        )),
                )
                .children(
                    bar(entry).map(|bar| div().absolute().left_3().right_3().bottom_2().child(bar)),
                );
            let card = input::clickable(
                theme::pointer(div().id(("resume", index)))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(title(entry))
                    .w_full()
                    .p_1()
                    .rounded_lg()
                    .child(face),
                Spot::new(key.clone()).in_list(scroll, index),
                cx,
                move |view, _, window, cx| resume(view, chosen.clone(), window, cx),
            );
            let chosen = entry.clone();
            // «Quitar» solo se ve con el puntero o el foco en su tarjeta; se sigue pintando
            // para que las flechas y el mando lleguen a él.
            let group = SharedString::from(key.clone());
            let out = format!("{key}/remove");
            let shown = input::is_focused(&key, window, cx) || input::is_focused(&out, window, cx);
            let remove = input::clickable(
                icon_button(
                    ("remove", index),
                    icon::TRASH,
                    format!("Quitar {} de Continuar viendo", title(entry)),
                    Some(&out),
                    theme::text_secondary(),
                )
                .debug_selector(move || {
                    let state = if shown { "shown" } else { "hidden" };
                    format!("remove-{index}-{state}")
                })
                .when(!shown, |remove| remove.opacity(0.))
                .group_hover(group.clone(), |style| style.opacity(1.)),
                Spot::new(out.clone()).in_list(scroll, index),
                cx,
                move |view, _, window, cx| remove(view, chosen.clone(), window, cx),
            );
            div()
                .group(group)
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
                                    progress_text(entry.position_secs, entry.duration_secs),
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
/// Título de la entrada, con temporada y número si es un episodio.
pub(crate) fn title(entry: &ProgressEntry) -> String {
    match (entry.season, entry.episode) {
        (Some(season), Some(episode)) => format!("{} · T{season} E{episode}", entry.title.name),
        _ => entry.title.name.clone(),
    }
}

/// Barra con lo que se ha visto; `None` si no se conoce la duración.
pub(crate) fn bar(entry: &ProgressEntry) -> Option<Div> {
    Some(track(entry.position_secs, entry.duration_secs?))
}

fn track(position: f64, duration: f64) -> Div {
    let fraction = (position / duration).clamp(0., 1.) as f32;
    div()
        .debug_selector(|| "progress-bar".into())
        .w_full()
        .h(px(4.))
        .rounded_full()
        .bg(theme::progress_track())
        .child(
            div()
                .w(relative(fraction))
                .h_full()
                .rounded_full()
                .bg(theme::ivory()),
        )
}

/// Posición y duración de lo que se dejó a medias, para la ficha.
pub(crate) type Resume = (f64, f64);

/// Sin duración, o ya pasada, no hay avance que enseñar.
pub(crate) fn resume(position: f64, duration: Option<f64>) -> Option<Resume> {
    duration
        .filter(|duration| *duration > position)
        .map(|duration| (position, duration))
}

/// El botón de una ficha con su avance debajo, del mismo ancho (CA-70.6).
pub(crate) fn with_bar(button: AnyElement, resume: Option<Resume>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .child(button)
        // El botón ya trae alrededor el aire del anillo de foco.
        .children(resume.map(|(at, total)| div().mx(px(RING_ROOM)).mt_1().child(track(at, total))))
}

/// «Quedan 1 h 5 min».
pub(crate) fn left_text((position, duration): Resume) -> String {
    progress_text(position, Some(duration))
}

/// Lo que falta si se conoce la duración; si no, hasta dónde se llegó.
fn progress_text(position: f64, duration: Option<f64>) -> String {
    match duration.filter(|duration| *duration > position) {
        Some(duration) => {
            let left = runtime(((duration - position) / 60.).ceil() as u16);
            let verb = if left == "1 min" || left == "1 h" {
                "Queda"
            } else {
                "Quedan"
            };
            format!("{verb} {left}")
        }
        None => format!("Visto hasta {}", runtime((position / 60.).max(1.) as u16)),
    }
}

#[cfg(test)]
mod tests {
    use super::{progress_text, resume};

    /// CA-70.6: sin duración, o ya pasada, no hay avance que enseñar.
    #[test]
    fn what_is_left_shows_only_with_a_known_duration() {
        assert_eq!(resume(6100., Some(8800.)), Some((6100., 8800.)));
        assert_eq!(resume(6100., None), None);
        assert_eq!(resume(700., Some(600.)), None);
    }

    #[test]
    fn progress_reads_as_time_left_or_time_seen() {
        assert_eq!(progress_text(6100., Some(8800.)), "Quedan 45 min");
        assert_eq!(progress_text(100., Some(4000.)), "Quedan 1 h 5 min");
        assert_eq!(progress_text(100., Some(3700.)), "Queda 1 h");
        assert_eq!(progress_text(590., Some(600.)), "Queda 1 min");
        assert_eq!(progress_text(6100., None), "Visto hasta 1 h 41 min");
        assert_eq!(progress_text(20., None), "Visto hasta 1 min");
        assert_eq!(progress_text(700., Some(600.)), "Visto hasta 11 min");
    }
}
