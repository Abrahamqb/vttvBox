//! Diálogo de fuentes de una película o un episodio (HU-17).

use crate::input::{self, Spot};
use crate::movie_view::MovieView;
use crate::theme;
use crate::widgets::button::button;
use application::{Connection, StreamsReport};
use domain::{Stream, StreamSource};
use gpui::{Context, Div, FontWeight, ScrollHandle, div, prelude::*, px, relative};

pub(crate) const DIALOG: &str = "sources";
pub(crate) const TRIGGER: &str = "movie/play";

pub(crate) enum StreamsState {
    Loading,
    Failed(String),
    Ready(StreamsReport),
}

pub(crate) struct Panel<'a> {
    pub title: String,
    pub subject: &'static str,
    pub state: &'a StreamsState,
    pub scroll: &'a ScrollHandle,
    pub engine_on: bool,
    pub waiting: bool,
    pub error: Option<&'a str>,
}

impl Panel<'_> {
    pub fn render(self, cx: &mut Context<MovieView>) -> gpui::AnyElement {
        let close = input::clickable(
            button("sources-close", "Cerrar", theme::surface_2()),
            Spot::new("sources/close").in_dialog(DIALOG),
            cx,
            |view, _, _, cx| view.dismiss_sources(cx),
        );
        let body = match self.state {
            StreamsState::Loading => div()
                .debug_selector(|| "sources-loading".into())
                .child("Buscando fuentes…")
                .into_any_element(),
            StreamsState::Failed(message) => div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(error_box(message))
                .child(retry(cx))
                .into_any_element(),
            StreamsState::Ready(report) => self.list(report, cx).into_any_element(),
        };
        let panel = div()
            .w_full()
            .max_w(px(640.))
            .max_h(relative(0.8))
            .flex()
            .flex_col()
            .gap_4()
            .p_6()
            .rounded(px(12.))
            .bg(theme::glass_panel())
            .text_color(theme::text())
            .border_1()
            .border_color(theme::border())
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_start()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(secondary().child(self.title))
                            .child(
                                div()
                                    .text_size(px(28.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Elegir fuente"),
                            ),
                    )
                    .child(close),
            )
            .when(self.waiting, |panel| {
                panel.child(
                    div()
                        .debug_selector(|| "sources-waiting".into())
                        .text_color(theme::warning())
                        .child("Activando el motor de torrents…"),
                )
            })
            .children(self.error.map(error_box))
            .child(body)
            .child(
                secondary()
                    .flex()
                    .flex_wrap()
                    .flex_shrink_0()
                    .gap_x_5()
                    .gap_y_2()
                    .border_t_1()
                    .border_color(theme::border())
                    .pt_3()
                    .child(shortcut("↑ ↓", "Navegar"))
                    .child(shortcut("Enter", "Elegir"))
                    .child(shortcut("Esc", "Cerrar")),
            );
        input::dialog(
            DIALOG,
            div()
                .absolute()
                .inset_0()
                .px_4()
                .flex()
                .items_center()
                .justify_center()
                .child(panel),
            cx,
        )
    }

    fn list(&self, report: &StreamsReport, cx: &mut Context<MovieView>) -> gpui::Stateful<Div> {
        if report.installed == 0 {
            return div()
                .id("sources-list")
                .debug_selector(|| "sources-empty".into())
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Aún no tienes addons"),
                )
                .child("Las fuentes para ver títulos vienen de los addons que instales.")
                .child(input::clickable(
                    button("sources-addons", "Ir a Addons", theme::selection_fill())
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Ir a Addons"),
                    Spot::new("sources/addons").in_dialog(DIALOG).initial(),
                    cx,
                    |view, _, _, cx| {
                        view.dismiss_sources(cx);
                        cx.emit(crate::movie_view::OpenAddons);
                    },
                ));
        }
        div()
            .id("sources-list")
            .track_scroll(self.scroll)
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .children(connection_line(report).map(|line| secondary().child(line)))
            .children(report.streams().enumerate().map(|(i, stream)| {
                let spot = Spot::new(format!("sources/row/{i}"))
                    .in_dialog(DIALOG)
                    .in_list(
                        self.scroll,
                        i + usize::from(report.connection == Connection::Slow),
                    );
                let chosen = stream.clone();
                input::clickable(
                    row(i, stream, self.engine_on),
                    if i == 0 { spot.initial() } else { spot },
                    cx,
                    move |view, _, window, cx| view.play(&chosen, window, cx),
                )
            }))
            .when(report.streams().next().is_none(), |list| {
                list.child(self.nothing(report, cx))
            })
    }

    /// Sin ninguna fuente: un solo mensaje, que distingue entre que no las haya y que no
    /// respondiera nadie, y «Reintentar» (AD-76). El detalle de cada fallo va al registro.
    fn nothing(&self, report: &StreamsReport, cx: &mut Context<MovieView>) -> Div {
        let silent = !report.addons.is_empty() && report.addons.iter().all(|a| a.result.is_err());
        let (selector, message) = if silent {
            (
                "sources-silent",
                "Los addons no respondieron. Revisa tu conexión e inténtalo de nuevo.".to_owned(),
            )
        } else {
            (
                "sources-unavailable",
                format!(
                    "No hay fuentes para {}. Prueba más tarde o instala otro addon.",
                    self.subject
                ),
            )
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(div().debug_selector(|| selector.into()).child(message))
            .child(retry(cx))
    }
}

fn retry(cx: &mut Context<MovieView>) -> gpui::Stateful<Div> {
    input::clickable(
        button("sources-retry", "Reintentar", theme::surface_2()),
        Spot::new("sources/retry").in_dialog(DIALOG).initial(),
        cx,
        |view, _, _, cx| view.retry_sources(cx),
    )
}

fn row(index: usize, stream: &Stream, engine_on: bool) -> gpui::Stateful<Div> {
    let torrent = matches!(stream.source, StreamSource::Torrent(_));
    let mut subtitles: Vec<_> = stream
        .subtitles
        .iter()
        .map(|subtitle| subtitle.lang.trim())
        .filter(|lang| !lang.is_empty())
        .collect();
    subtitles.sort_unstable();
    subtitles.dedup();
    let name = match stream.name.trim() {
        "" if stream.description.trim().is_empty() => "Fuente sin nombre",
        "" => stream.description.trim(),
        name => name,
    };
    let description = stream.description.trim();
    theme::pointer(div().id(("source", index)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(if torrent && !engine_on {
            format!("Activar motor para ver {name}")
        } else {
            format!("Reproducir {name}")
        })
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_3()
        .p_3()
        .rounded(px(10.))
        .bg(theme::surface_color())
        .border_1()
        .border_color(theme::border())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(stream.addon.clone()),
                )
                .child(div().text_sm().child(name.to_owned()))
                .when(!description.is_empty() && description != name, |content| {
                    content.child(secondary().child(description.to_owned()))
                })
                .children(stream.seeders().filter(|_| torrent).map(|seeders| {
                    secondary()
                        .debug_selector(|| format!("source-seeds-{index}"))
                        .child(match seeders {
                            1 => "1 semilla".to_owned(),
                            _ => format!("{seeders} semillas"),
                        })
                }))
                .children(stream.size_bytes.map(|size| {
                    secondary()
                        .debug_selector(|| format!("source-size-{index}"))
                        .child(video_size(size))
                }))
                .when(!stream.subtitles.is_empty(), |content| {
                    let label = if subtitles.is_empty() {
                        "Subtítulos externos".to_owned()
                    } else {
                        format!("Subtítulos externos: {}", subtitles.join(" · "))
                    };
                    content.child(
                        secondary()
                            .debug_selector(|| format!("source-subtitles-{index}"))
                            .child(label),
                    )
                })
                .when(torrent, |content| {
                    content.child(
                        secondary()
                            .text_color(theme::warning())
                            .child(if engine_on {
                                "Torrent"
                            } else {
                                "Torrent · Activa el motor para verla"
                            }),
                    )
                }),
        )
        .child(if torrent && !engine_on {
            "Activar motor"
        } else {
            "▶"
        })
}

fn video_size(bytes: u64) -> String {
    let mut size = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if size < 1000. {
            return format!("{size:.1} {unit}");
        }
        size /= 1000.;
    }
    format!("{size:.1} TB")
}

fn secondary() -> Div {
    div().text_sm().text_color(theme::text_secondary())
}

fn shortcut(key: &'static str, label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .px_2()
                .rounded_md()
                .border_1()
                .border_color(theme::border())
                .child(key),
        )
        .child(label)
}

fn error_box(message: &str) -> Div {
    div()
        .debug_selector(|| "sources-error".into())
        .flex_shrink_0()
        .p_2()
        .rounded_md()
        .bg(theme::surface_2())
        .border_1()
        .border_color(theme::error())
        .child(message.to_owned())
}

fn connection_line(report: &StreamsReport) -> Option<String> {
    (report.connection == Connection::Slow).then(|| {
        format!(
            "Tu conexión va lenta. La lista puede tardar hasta {} segundos.",
            report.connection.addon_wait().as_secs()
        )
    })
}
