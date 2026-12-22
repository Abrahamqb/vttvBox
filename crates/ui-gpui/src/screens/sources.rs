//! Diálogo de fuentes de una película o un episodio (HU-17). Las fuentes llegan addon a addon
//! sin que la lista salte bajo la persona (HU-45, AD-80).

use crate::input::{self, Spot};
use crate::movie_view::MovieView;
use crate::movie_view::checks::{self, Check, FileKey};
use crate::theme;
use crate::torrent_panel::Engine;
use crate::widgets::button::{RING_ROOM, button, icon_button};
use crate::widgets::icon::{self, glyph};
use crate::widgets::selectable::chip;
use crate::widgets::side_panel::SidePanel;
use application::{Connection, Order, StreamsReport};
use domain::{Language, Stream, StreamSource};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Element, ElementId, FontWeight,
    GlobalElementId, InspectorElementId, LayoutId, Pixels, Point, ScrollHandle, SharedString,
    Window, div, point, prelude::*, px, rems,
};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub(crate) const DIALOG: &str = "sources";
pub(crate) const TRIGGER: &str = "movie/play";
/// Fichas de orden sobre la lista (CA-64.3).
const BY_LANGUAGE: &str = "sources/order/language";
const BY_SEEDS: &str = "sources/order/seeds";

/// Tras moverse las filas, cuánto se ignora un clic que no caiga en la fila bajo el puntero.
pub(crate) const CLICK_GRACE: Duration = Duration::from_millis(500);

/// Posición del addon y del stream dentro de su respuesta: identifica una fila aunque se mueva.
pub(crate) type RowId = (usize, usize);

pub(crate) fn row_key((addon, stream): RowId) -> String {
    format!("sources/row/{addon}-{stream}")
}

/// Botón «Comprobar idioma» de una fila.
pub(crate) fn check_key((addon, stream): RowId) -> String {
    format!("sources/check/{addon}-{stream}")
}

/// Si la fila lleva el botón de comprobar (CA-65.2).
pub(crate) fn checkable(engine_on: bool, stream: &Stream, state: Option<&Check>) -> bool {
    engine_on
        && matches!(stream.source, StreamSource::Torrent(_))
        && stream.languages().is_empty()
        && !matches!(state, Some(Check::Known(_)))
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
    /// Fila bajo el puntero ahora: su texto completo sale al pie.
    pointed: Option<RowId>,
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
    /// La persona cambió el orden: lo siguiente es una lista nueva, y un clic recién movidas las
    /// filas no cuenta.
    pub(crate) fn reorder(&mut self, now: Instant) {
        *self = Self {
            moved_at: Some(now),
            ..Self::default()
        };
    }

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
        // Con el consentimiento del motor encima, o en una ficha de orden, no se quita el foco.
        let on_top = input::last_dialog(cx) == Some(DIALOG)
            && ![BY_LANGUAGE, BY_SEEDS]
                .iter()
                .any(|key| input::is_focused(key, window, cx));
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
        // El foco en el botón de una fila cuenta como el de la fila, y como haberla tocado.
        let on_check = old
            .clone()
            .find(|&i| input::is_focused(&check_key(self.rows[i]), window, cx));
        self.touched |= on_check.is_some();
        let anchor = if self.touched {
            let focused = on_check.or_else(|| {
                old.clone()
                    .find(|&i| input::is_focused(&row_key(self.rows[i]), window, cx))
            });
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

    pub(crate) fn pointed(&self) -> Option<RowId> {
        self.pointed
    }

    /// Un clic recién movida la lista pudo apuntarse a otra fuente. El teclado y el mando
    /// siguen a la fila enfocada y no se filtran.
    fn point(&mut self, row: RowId, over: bool) {
        if over {
            self.pointed = Some(row);
        } else if self.pointed == Some(row) {
            self.pointed = None;
        }
    }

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
    /// Las fuentes de `state` ya ordenadas, una vez por pintado.
    pub ranked: &'a [(RowId, &'a Stream)],
    pub order: Order<'a>,
    /// Lo comprobado y lo que se está comprobando (HU-65).
    pub checks: &'a HashMap<FileKey, Check>,
    /// Idioma del perfil; `None` no pinta fichas ni aviso.
    pub language: Option<Language>,
    /// `language` es el original del título (CA-60.2).
    pub original: bool,
    pub scroll: &'a ScrollHandle,
    /// Falta algún addon por responder.
    pub searching: bool,
    pub anchor: Option<Anchor>,
    /// La lista ya se tocó: necesita sitio de sobra para mantener una fila donde estaba.
    pub touched: bool,
    pub engine: Engine,
    /// Lo del idioma está encendido en Configuración (HU-61).
    pub languages: bool,
    pub focused: Option<RowId>,
    pub pointed: Option<RowId>,
    pub waiting: bool,
    pub error: Option<&'a str>,
}

impl Panel<'_> {
    pub fn render(self, cx: &mut Context<MovieView>) -> gpui::AnyElement {
        let rows = !self.ranked.is_empty();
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
                .flex_1()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(error_box(message))
                .when(*retryable, |panel| panel.child(retry(cx)))
                .into_any_element(),
            StreamsState::Ready(report) => self.list(report, cx).into_any_element(),
        };
        let mut content = Vec::new();
        content.extend(
            fixed
                .then(|| self.engine_slot(cx))
                .flatten()
                .map(IntoElement::into_any_element),
        );
        content.extend(self.error.map(|error| error_box(error).into_any_element()));
        content.extend(
            self.language
                .filter(|_| fixed)
                .map(|language| self.order_chips(language, cx).into_any_element()),
        );
        content.push(body);
        if fixed {
            // Sin idioma no hay franja de fichas: el estado va en un hueco propio. Está siempre,
            // para que nada mueva la lista.
            if self.language.is_none() {
                content.push(
                    secondary()
                        .h(rems(1.25))
                        .flex_shrink_0()
                        .children(self.status())
                        .into_any_element(),
                );
            }
            content.push(self.detail(cx).into_any_element());
        }
        SidePanel {
            dialog: DIALOG,
            subject: self.title,
            title: "Elegir fuente",
            close_key: "sources/close",
        }
        .render(content, |view, cx| view.dismiss_sources(cx), cx)
    }

    /// Que faltan addons o que ninguna fuente trae el idioma; nunca las dos a la vez.
    fn status(&self) -> Option<Div> {
        if self.searching && !self.ranked.is_empty() {
            return Some(
                div()
                    .debug_selector(|| "sources-more".into())
                    .child("Buscando más fuentes…"),
            );
        }
        self.undeclared().map(|language| {
            div()
                .debug_selector(|| "sources-no-language".into())
                .child(format!(
                    "Ninguna fuente dice que tenga audio en {}.",
                    spoken(language)
                ))
        })
    }

    /// El idioma del perfil si, ya con todas las respuestas, ninguna fuente dice traerlo
    /// (CA-64.5).
    fn undeclared(&self) -> Option<Language> {
        let language = self.language.filter(|_| !self.searching)?;
        let none = !self.ranked.is_empty()
            && self
                .ranked
                .iter()
                .all(|(_, stream)| language.distance(&audio(&self.order, stream)) >= 3);
        none.then_some(language)
    }

    /// El idioma primero o más semillas; de alto fijo, para que la lista no se mueva.
    fn order_chips(&self, language: Language, cx: &mut Context<MovieView>) -> Div {
        let by_seeds = self.order.language.is_none();
        let first = match language {
            _ if self.original => "Idioma original primero",
            Language::SpanishSpain => "Castellano primero",
            Language::English => "Inglés primero",
            Language::Japanese => "Japonés primero",
            _ => "Latino primero",
        };
        let chips = [
            (BY_LANGUAGE, first, false),
            (BY_SEEDS, "Más semillas", true),
        ]
        .map(|(key, label, seeds)| {
            input::clickable(
                chip(key, label.into(), seeds == by_seeds).debug_selector(move || key.to_owned()),
                Spot::new(key).in_dialog(DIALOG),
                cx,
                move |view, _, _, cx| view.order_by_seeds(seeds, cx),
            )
        });
        div()
            .debug_selector(|| "sources-order".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .h(rems(2.75))
            .mx(px(-RING_ROOM))
            .children(chips)
            // A la derecha y en el alto de las fichas: caben dos líneas y nada se mueve.
            .child(
                secondary()
                    .flex_1()
                    .min_w_0()
                    .pr(px(RING_ROOM))
                    .text_xs()
                    .text_right()
                    .children(self.status()),
            )
    }

    /// Un solo aviso del motor apagado en la cabecera, con su botón; de alto fijo porque el
    /// consentimiento y la activación cambian su texto y la lista no debe moverse.
    fn engine_slot(&self, cx: &mut Context<MovieView>) -> Option<Div> {
        let slot = div()
            .flex()
            .flex_shrink_0()
            .h(rems(2.75))
            .items_center()
            .gap_3()
            .text_sm()
            .text_color(theme::warning());
        if self.waiting || self.engine == Engine::Starting {
            return Some(
                slot.child(
                    div()
                        .debug_selector(|| "sources-waiting".into())
                        .child("Activando el motor de torrents…"),
                ),
            );
        }
        (self.engine != Engine::On).then(|| {
            slot.debug_selector(|| "sources-engine-off".into())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child("El motor de torrents está apagado."),
                )
                .child(input::clickable(
                    button("sources-engine-on", "Activar", theme::selection_fill())
                        .text_color(theme::text())
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Activar el motor de torrents"),
                    Spot::new("sources/engine").in_dialog(DIALOG),
                    cx,
                    |view, _, _, cx| view.ask_engine(cx),
                ))
        })
    }

    /// Texto completo de la fuente enfocada o bajo el puntero, según con qué se esté moviendo.
    fn detail(&self, cx: &mut Context<MovieView>) -> gpui::Stateful<Div> {
        let row = if input::ring_visible(cx) {
            self.focused.or(self.pointed)
        } else {
            self.pointed.or(self.focused)
        };
        let text = match self.state {
            StreamsState::Ready(_) => row.and_then(|row| {
                self.ranked
                    .iter()
                    .find(|(id, _)| *id == row)
                    .map(|(_, stream)| full_text(stream))
            }),
            _ => None,
        };
        secondary()
            .id("sources-detail")
            .debug_selector(|| "sources-detail".into())
            .flex_shrink_0()
            // Tres líneas; el resto del texto se alcanza desplazando.
            .h(rems(3.75))
            .overflow_y_scroll()
            .text_xs()
            .children(text.map(SharedString::from))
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
                    Spot::new("sources/addons").in_dialog(DIALOG).initial(),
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
            .debug_selector(|| "sources-list".into())
            .track_scroll(self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1p5()
            .children(connection_line(report).map(|line| secondary().child(line)))
            .children(
                self.ranked
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(i, (id, stream))| {
                        let spot = Spot::new(row_key(id))
                            .in_dialog(DIALOG)
                            .in_list(self.scroll, i + lead(report));
                        let chosen = stream.clone();
                        let engine_on = self.engine == Engine::On;
                        let state = checks::state(self.checks, stream);
                        let audio = audio_label(audio(&self.order, stream), self.language)
                            .filter(|_| self.languages);
                        // Sin idioma que decir, en su sitio va cómo va la comprobación.
                        let note = state
                            .filter(|_| self.languages && audio.is_none())
                            .map(check_note);
                        let check = self.check_button(id, stream, state).map(|button| {
                            let spot = Spot::new(check_key(id))
                                .in_dialog(DIALOG)
                                .in_list(self.scroll, i + lead(report));
                            let file = match &stream.source {
                                StreamSource::Torrent(file) => Some(file.clone()),
                                StreamSource::Url(_) => None,
                            };
                            input::clickable(button, spot, cx, move |view, event, _, cx| {
                                // Pulsarlo no reproduce.
                                cx.stop_propagation();
                                let now = cx.background_executor().now();
                                if !view.listing.stale_click(event, id, now)
                                    && let Some(file) = file.clone()
                                {
                                    view.check(file, cx);
                                }
                            })
                        });
                        let row = row(id, stream, engine_on, audio, note)
                            .children(check)
                            .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
                                view.listing.point(id, *hovered);
                                cx.notify();
                            }));
                        let row = input::clickable(
                            row,
                            if i == 0 { spot.initial() } else { spot },
                            cx,
                            move |view, event, window, cx| {
                                let now = cx.background_executor().now();
                                if !view.listing.stale_click(event, id, now)
                                    && !view.checks.just_settled(&chosen, event, now)
                                {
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
                    }),
            )
            .when(self.ranked.is_empty(), |list| {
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

    fn check_button(
        &self,
        id: RowId,
        stream: &Stream,
        state: Option<&Check>,
    ) -> Option<gpui::Stateful<Div>> {
        let on = self.languages && self.engine == Engine::On;
        checkable(on, stream, state).then(|| {
            let key = check_key(id);
            let tint = if state == Some(&Check::Checking) {
                theme::border()
            } else {
                theme::text_secondary()
            };
            icon_button(
                SharedString::from(key.clone()),
                icon::VOLUME_SEARCH,
                "Comprobar idioma",
                Some(&key),
                tint,
            )
            .debug_selector(move || key.clone())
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

/// Dos líneas de alto fijo: resolución en su columna; tamaño, semillas y addon; y la versión.
fn row(
    (addon, n): RowId,
    stream: &Stream,
    engine_on: bool,
    audio: Option<String>,
    note: Option<&'static str>,
) -> gpui::Stateful<Div> {
    let torrent = matches!(stream.source, StreamSource::Torrent(_));
    let version = version_of(stream);
    let fact = |data: &'static [u8], text: String| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(glyph(data, theme::text_secondary()).size_3p5())
            .child(text)
    };
    let name = accessible_name(stream, engine_on, audio.as_deref(), note);
    let facts = div()
        .flex()
        .items_center()
        .gap_3()
        .text_sm()
        .whitespace_nowrap()
        .children(stream.size().map(|size| {
            div()
                .debug_selector(move || format!("source-size-{addon}-{n}"))
                .flex_none()
                .child(video_size(size))
        }))
        .children(stream.seeders().filter(|_| torrent).map(|seeders| {
            fact(icon::USERS, seeders.to_string())
                .debug_selector(move || format!("source-seeds-{addon}-{n}"))
        }))
        .children(audio.map(|audio| {
            fact(icon::VOLUME, audio).debug_selector(move || format!("source-audio-{addon}-{n}"))
        }))
        .children(note.map(|note| {
            fact(icon::VOLUME, note.to_owned())
                .text_color(theme::text_secondary())
                .debug_selector(move || format!("source-check-{addon}-{n}"))
        }))
        .when(!stream.subtitles.is_empty(), |line| {
            line.child(
                fact(icon::CAPTIONS, languages(stream))
                    .debug_selector(move || format!("source-subtitles-{addon}-{n}")),
            )
        })
        .when(torrent && !engine_on, |line| {
            line.child(
                div()
                    .flex_none()
                    .text_color(theme::warning())
                    .child("Torrent"),
            )
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(theme::text_secondary())
                .child(stream.addon.clone()),
        );
    theme::pointer(div().id(SharedString::from(row_key((addon, n)))))
        .debug_selector(move || format!("source-{addon}-{n}"))
        .role(gpui::accesskit::Role::Button)
        .aria_label(name)
        .flex()
        .flex_shrink_0()
        .h(rems(3.5))
        .items_center()
        .gap_3()
        .px_3()
        .rounded_md()
        .bg(theme::surface_2())
        .child(
            div()
                .w(rems(3.75))
                .flex_none()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .children(resolution_label(stream.resolution())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(facts)
                .child(
                    div()
                        .text_sm()
                        .text_color(theme::text_secondary())
                        .truncate()
                        .child(version),
                ),
        )
}

fn version_of(stream: &Stream) -> String {
    match stream.version_name() {
        name if name.is_empty() => "Fuente sin nombre".to_owned(),
        name => name,
    }
}

fn resolution_label(lines: u16) -> Option<String> {
    match lines {
        0 => None,
        4320 => Some("8K".into()),
        2160 => Some("4K".into()),
        lines => Some(format!("{lines}p")),
    }
}

fn seeds_text(seeders: u32) -> String {
    match seeders {
        1 => "1 semilla".to_owned(),
        _ => format!("{seeders} semillas"),
    }
}

/// Lo que oye un lector de pantalla: los mismos datos que se ven en la fila.
fn accessible_name(
    stream: &Stream,
    engine_on: bool,
    audio: Option<&str>,
    note: Option<&str>,
) -> String {
    let torrent = matches!(stream.source, StreamSource::Torrent(_));
    let action = if torrent && !engine_on {
        "Activar motor para ver"
    } else {
        "Reproducir"
    };
    [
        Some(action.to_owned()),
        resolution_label(stream.resolution()),
        stream.size().map(video_size),
        stream.seeders().filter(|_| torrent).map(seeds_text),
        audio.map(|audio| format!("audio {}", audio.to_lowercase())),
        note.map(str::to_lowercase),
        Some(stream.addon.clone()),
        (!stream.subtitles.is_empty()).then(|| format!("subtítulos {}", languages(stream))),
        Some(version_of(stream)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ")
}

/// Idiomas de audio de una fuente: los comprobados, que entran por `Order::known` (HU-65), o
/// los que declara su texto.
fn audio(order: &Order<'_>, stream: &Stream) -> Vec<Language> {
    (order.known)(stream)
        .filter(|found| !found.is_empty())
        .unwrap_or_else(|| stream.languages())
}

/// Lo que dice la fila de una comprobación sin idioma que mostrar (CA-65.3).
fn check_note(check: &Check) -> &'static str {
    match check {
        Check::Checking => "Comprobando…",
        Check::Failed => "No se pudo comprobar",
        Check::Known(_) => "Idioma sin indicar",
    }
}

/// Como mucho dos, primero el del perfil; «Otro idioma» solo si no se sabe de ninguno más.
fn audio_label(mut found: Vec<Language>, wanted: Option<Language>) -> Option<String> {
    if found.iter().any(|language| language.name().is_some()) {
        found.retain(|language| language.name().is_some());
    }
    if let Some(wanted) = wanted {
        found.sort_by_key(|&language| wanted.distance(&[language]));
    }
    let mut names: Vec<_> = found
        .into_iter()
        .map(|language| language.name().unwrap_or("Otro idioma"))
        .collect();
    names.dedup();
    names.truncate(2);
    (!names.is_empty()).then(|| names.join(" · "))
}

/// Cómo se nombra el audio de un perfil en un aviso.
pub(crate) fn spoken(language: Language) -> String {
    match language {
        Language::SpanishLatam | Language::SpanishSpain | Language::Spanish => "español".into(),
        other => other
            .name()
            .map_or_else(|| "su idioma original".into(), str::to_lowercase),
    }
}

fn languages(stream: &Stream) -> String {
    let mut languages: Vec<_> = stream
        .subtitles
        .iter()
        .map(|subtitle| subtitle.lang.trim())
        .filter(|lang| !lang.is_empty())
        .collect();
    languages.sort_unstable();
    languages.dedup();
    if languages.is_empty() {
        "externos".to_owned()
    } else {
        languages.join(" · ")
    }
}

/// El texto tal como lo declara el addon, sin recortar.
fn full_text(stream: &Stream) -> String {
    let parts = [stream.name.trim(), stream.description.trim()];
    let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join("\n")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_names_at_most_two_languages_with_the_profile_one_first() {
        use Language::*;
        for (found, wanted, expected) in [
            (vec![], Some(SpanishLatam), None),
            (vec![Language::OTHER], None, Some("Otro idioma")),
            (vec![Language::OTHER, English], None, Some("Inglés")),
            (
                vec![Other(*b"fra"), Japanese],
                None,
                Some("Francés · Japonés"),
            ),
            (
                vec![Other(*b"tlh"), Language::OTHER],
                None,
                Some("Otro idioma"),
            ),
            (
                vec![English, SpanishSpain, SpanishLatam],
                Some(SpanishLatam),
                Some("Latino · Castellano"),
            ),
            (
                vec![Spanish, English],
                Some(English),
                Some("Inglés · Español"),
            ),
        ] {
            assert_eq!(audio_label(found, wanted).as_deref(), expected);
        }
    }

    #[test]
    fn the_accessible_name_says_resolution_size_seeds_and_addon() {
        let mut stream = Stream {
            addon: "Prueba".into(),
            name: "Prueba\n4k".into(),
            description: "Versión.larga.mkv\n👤 45 💾 2.1 GB".into(),
            size_bytes: None,
            source: StreamSource::Torrent(domain::TorrentFile {
                info_hash: "a".repeat(40),
                file_index: None,
                trackers: vec![],
            }),
            subtitles: vec![],
        };
        assert!(
            accessible_name(&stream, true, None, Some("Idioma sin indicar"))
                .contains("idioma sin indicar, Prueba")
        );
        assert_eq!(
            accessible_name(&stream, false, None, None),
            "Activar motor para ver, 4K, 2.1 GB, 45 semillas, Prueba, Versión.larga.mkv"
        );
        assert!(
            accessible_name(&stream, true, Some("Latino · Inglés"), None)
                .contains("audio latino · inglés, Prueba")
        );
        stream.description = String::new();
        stream.name = String::new();
        assert_eq!(
            accessible_name(&stream, true, None, None),
            "Reproducir, Prueba, Fuente sin nombre"
        );
    }
}
