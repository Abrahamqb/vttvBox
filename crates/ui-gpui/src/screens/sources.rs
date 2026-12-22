//! Diálogo de fuentes de una película o un episodio (HU-17). Las fuentes llegan addon a addon
//! sin que la lista salte bajo la persona (HU-45, AD-80).

use crate::input::{self, Spot};
use crate::movie_view::MovieView;
use crate::theme;
use crate::widgets::button::button;
use crate::widgets::button::icon_button;
use crate::widgets::icon::{self, glyph};
use application::{Connection, StreamsReport};
use domain::{Stream, StreamSource};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Element, ElementId, FontWeight,
    GlobalElementId, InspectorElementId, LayoutId, Pixels, Point, ScrollHandle, Window, div, point,
    prelude::*, px, relative,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub(crate) const DIALOG: &str = "sources";
pub(crate) const TRIGGER: &str = "movie/play";

/// Tras moverse las filas, cuánto se ignora un clic que no caiga en la fila bajo el puntero.
const CLICK_GRACE: Duration = Duration::from_millis(500);

/// Posición del addon y del stream dentro de su respuesta: identifica una fila aunque se mueva.
pub(crate) type RowId = (usize, usize);

fn row_key((addon, stream): RowId) -> String {
    format!("sources/row/{addon}-{stream}")
}

/// Lo que la lista pintó la última vez, para que no salte al llegar más fuentes (AD-80).
#[derive(Default)]
pub(crate) struct Listing {
    rows: Vec<RowId>,
    /// Dónde estaba el puntero al abrir: quieto ahí no cuenta como haber tocado la lista.
    pointer: Option<Point<Pixels>>,
    moves: u64,
    /// La persona movió el foco, desplazó la lista o puso el puntero sobre una fila.
    touched: bool,
    /// Fila que estaba bajo el puntero en el último cambio.
    hovered: Option<RowId>,
    /// Última vez que cambiaron de sitio las filas que ya se veían.
    moved_at: Option<Instant>,
}

/// Fila que debe seguir a `y` píxeles del borde de arriba de la lista.
#[derive(Clone, Copy)]
pub(crate) struct Anchor {
    row: RowId,
    y: Pixels,
}

impl Listing {
    /// Se llama antes de pintar `rows`, con las medidas del fotograma anterior todavía en
    /// `scroll`; `lead` son los hijos de la lista que van antes de las filas.
    pub(crate) fn sync(
        &mut self,
        rows: Vec<RowId>,
        lead: usize,
        scroll: &ScrollHandle,
        window: &Window,
        cx: &mut App,
    ) -> Option<Anchor> {
        let pointer = window.mouse_position();
        let opened_at = *self.pointer.get_or_insert(pointer);
        if self.rows == rows {
            return None;
        }
        // Con el consentimiento del motor encima no se le quita el foco.
        let on_top = input::last_dialog(cx) == Some(DIALOG);
        if self.rows.is_empty() {
            self.moves = input::moves(cx);
            if let Some(&first) = rows.first().filter(|_| on_top) {
                input::refocus(row_key(first), cx);
            }
            self.rows = rows;
            return None;
        }
        let view = scroll.bounds();
        let offset = scroll.offset().y;
        let on_screen = |i: usize| {
            let mut bounds = scroll.bounds_for_item(i + lead)?;
            bounds.origin.y += offset;
            Some(bounds)
        };
        let old = 0..self.rows.len();
        let hovered = (pointer != opened_at && view.contains(&pointer))
            .then(|| {
                old.clone()
                    .find(|&i| on_screen(i).is_some_and(|row| row.contains(&pointer)))
            })
            .flatten();
        self.touched |= hovered.is_some() || offset != px(0.) || input::moves(cx) != self.moves;
        let anchor = if self.touched {
            let focused = old
                .clone()
                .find(|&i| input::is_focused(&row_key(self.rows[i]), window, cx));
            // Un foco que se dejó fuera de la vista no manda: se queda quieta la primera que se ve.
            let visible = |i: usize| {
                on_screen(i)
                    .is_some_and(|row| row.bottom() > view.top() && row.top() < view.bottom())
            };
            hovered
                .or(focused.filter(|&i| visible(i)))
                .or_else(|| old.clone().find(|&i| visible(i)))
                .and_then(|i| {
                    Some(Anchor {
                        row: self.rows[i],
                        y: on_screen(i)?.top() - view.top(),
                    })
                })
        } else {
            if let Some(&first) = rows.first().filter(|_| on_top) {
                input::refocus(row_key(first), cx);
            }
            None
        };
        self.hovered = hovered.map(|i| self.rows[i]);
        if !rows.starts_with(&self.rows) {
            self.moved_at = Some(cx.background_executor().now());
        }
        self.rows = rows;
        anchor
    }

    pub(crate) fn touched(&self) -> bool {
        self.touched
    }

    /// Un clic recién movida la lista pudo apuntarse a otra fuente. El teclado y el mando
    /// siguen a la fila enfocada y no se filtran.
    fn stale_click(&self, event: &ClickEvent, row: RowId, now: Instant) -> bool {
        matches!(event, ClickEvent::Mouse(_))
            && self.hovered != Some(row)
            && self
                .moved_at
                .is_some_and(|at| now.duration_since(at) < CLICK_GRACE)
    }
}

pub(crate) enum StreamsState {
    Loading,
    Failed { message: String, retryable: bool },
    Ready(StreamsReport),
}

pub(crate) struct Panel<'a> {
    pub title: String,
    pub subject: &'static str,
    pub state: &'a StreamsState,
    pub scroll: &'a ScrollHandle,
    /// Falta algún addon por responder.
    pub searching: bool,
    pub anchor: Option<Anchor>,
    /// La lista ya se tocó: necesita sitio de sobra para mantener una fila donde estaba.
    pub touched: bool,
    pub engine_on: bool,
    pub waiting: bool,
    pub error: Option<&'a str>,
}

impl Panel<'_> {
    pub fn render(self, cx: &mut Context<MovieView>) -> gpui::AnyElement {
        let close = input::clickable(
            icon_button(
                "sources-close",
                icon::CLOSE,
                "Cerrar",
                Some("sources/close"),
                theme::text(),
            ),
            Spot::new("sources/close").in_dialog(DIALOG),
            cx,
            |view, _, _, cx| view.dismiss_sources(cx),
        );
        let rows = match self.state {
            StreamsState::Ready(report) => report.streams().next().is_some(),
            _ => false,
        };
        // Con fuentes o a la espera de ellas el panel no cambia de alto: como va centrado,
        // movería todas las filas.
        let fixed = match self.state {
            StreamsState::Loading => true,
            StreamsState::Failed { .. } => false,
            StreamsState::Ready(_) => rows || self.searching,
        };
        let loading = || {
            div()
                .debug_selector(|| "sources-loading".into())
                .flex_1()
                .child("Buscando fuentes…")
                .into_any_element()
        };
        let body = match self.state {
            StreamsState::Loading => loading(),
            StreamsState::Ready(_) if !rows && self.searching => loading(),
            StreamsState::Failed { message, retryable } => div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(error_box(message))
                .when(*retryable, |panel| panel.child(retry(cx)))
                .into_any_element(),
            StreamsState::Ready(report) => self.list(report, cx).into_any_element(),
        };
        let panel = div()
            .w_full()
            .max_w(px(640.))
            .max_h(relative(0.8))
            .when(fixed, |panel| panel.h(relative(0.8)))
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
            .when(fixed, |panel| {
                // Su hueco está siempre, para que aparecer o irse no mueva la lista.
                panel.child(secondary().h(px(20.)).flex_shrink_0().when(
                    self.searching && rows,
                    |slot| {
                        slot.child(
                            div()
                                .debug_selector(|| "sources-more".into())
                                .child("Buscando más fuentes…"),
                        )
                    },
                ))
            })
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

    fn list(&self, report: &StreamsReport, cx: &mut Context<MovieView>) -> AnyElement {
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
                    Spot::new("sources/addons").in_dialog(DIALOG),
                    cx,
                    |view, _, _, cx| view.go_to_addons(cx),
                ))
                .into_any_element();
        }
        let anchored: Rc<Cell<Option<LayoutId>>> = Rc::default();
        // shortcut: una pantalla de hueco al final deja sitio para no mover la fila en listas
        // cortas, y permite desplazar hasta ese vacío. Medirlo justo si molesta.
        let room = self.touched.then(|| self.scroll.bounds().size.height);
        let list = div()
            .id("sources-list")
            .track_scroll(self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .children(connection_line(report).map(|line| secondary().child(line)))
            .children(report.ranked().enumerate().map(|(i, (id, stream))| {
                let spot = Spot::new(row_key(id))
                    .in_dialog(DIALOG)
                    .in_list(self.scroll, i + lead(report));
                let chosen = stream.clone();
                let row = input::clickable(
                    row(id, stream, self.engine_on),
                    if i == 0 { spot.initial() } else { spot },
                    cx,
                    move |view, event, window, cx| {
                        let now = cx.background_executor().now();
                        if !view.listing.stale_click(event, id, now) {
                            view.play(&chosen, window, cx);
                        }
                    },
                );
                match self.anchor {
                    Some(anchor) if anchor.row == id => {
                        let anchored = anchored.clone();
                        Hook {
                            child: row.into_any_element(),
                            on_layout: Box::new(move |layout| anchored.set(Some(layout))),
                            on_prepaint: Box::new(|_, _| {}),
                        }
                        .into_any_element()
                    }
                    _ => row.into_any_element(),
                }
            }))
            .when(report.streams().next().is_none(), |list| {
                list.child(self.nothing(report, cx))
            })
            .children(room.map(|height| div().h(height).flex_shrink_0()));
        match self.anchor {
            Some(anchor) => pinned(
                list.into_any_element(),
                anchored,
                anchor.y,
                self.scroll.clone(),
            )
            .into_any_element(),
            None => list.into_any_element(),
        }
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

/// Hijos de la lista antes de la primera fila.
pub(crate) fn lead(report: &StreamsReport) -> usize {
    usize::from(report.connection == Connection::Slow)
}

/// Envuelve un elemento para ver su `LayoutId` y actuar antes de que se prepare su pintado.
struct Hook {
    child: AnyElement,
    on_layout: Box<dyn Fn(LayoutId)>,
    on_prepaint: BeforePrepaint,
}

type BeforePrepaint = Box<dyn Fn(Bounds<Pixels>, &mut Window)>;

impl Element for Hook {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = self.child.request_layout(window, cx);
        (self.on_layout)(layout);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        (self.on_prepaint)(bounds, window);
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// Desplaza la lista entre el cálculo del diseño y su pintado para que la fila anclada
/// (`row`) quede donde estaba, sin un fotograma intermedio con el salto.
fn pinned(
    list: AnyElement,
    row: Rc<Cell<Option<LayoutId>>>,
    y: Pixels,
    scroll: ScrollHandle,
) -> Hook {
    Hook {
        child: list,
        on_layout: Box::new(|_| {}),
        on_prepaint: Box::new(move |list, window| {
            if let Some(row) = row.get() {
                let top = window.layout_bounds(row).top();
                scroll.set_offset(point(scroll.offset().x, list.top() + y - top));
            }
        }),
    }
}

fn row((addon, n): RowId, stream: &Stream, engine_on: bool) -> gpui::Stateful<Div> {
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
    theme::pointer(div().id(gpui::SharedString::from(row_key((addon, n)))))
        .debug_selector(move || format!("source-{addon}-{n}"))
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
                        .debug_selector(move || format!("source-seeds-{addon}-{n}"))
                        .child(match seeders {
                            1 => "1 semilla".to_owned(),
                            _ => format!("{seeders} semillas"),
                        })
                }))
                .children(stream.size_bytes.map(|size| {
                    secondary()
                        .debug_selector(move || format!("source-size-{addon}-{n}"))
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
                            .debug_selector(move || format!("source-subtitles-{addon}-{n}"))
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
            div().child("Activar motor")
        } else {
            div().child(glyph(icon::PLAY, theme::text()))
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
