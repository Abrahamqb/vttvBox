//! Diálogo de fuentes de una película o un episodio (HU-17). Las fuentes llegan addon a addon
//! sin que la lista salte bajo la persona (HU-45, AD-80).

use crate::input::{self, Spot};
use crate::movie_view::MovieView;
use crate::theme;
use crate::torrent_panel::Engine;
use crate::widgets::button::{button, icon_text_button};
use crate::widgets::icon::{self, glyph};
use crate::widgets::selectable::chip;
use crate::widgets::side_panel::SidePanel;
use application::{Connection, SourcePrefs, StreamsReport};
use domain::{Language, Stream, StreamSource};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Element, ElementId, FontWeight,
    GlobalElementId, InspectorElementId, LayoutId, Pixels, Point, ScrollHandle, SharedString,
    Window, div, point, prelude::*, px, rems,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub(crate) const DIALOG: &str = "sources";
pub(crate) const TRIGGER: &str = "movie/play";
/// Abre el filtro de idiomas, y su primera opción (HU-58).
pub(crate) const LANGUAGES: &str = "sources/languages";
pub(crate) const ALL_LANGUAGES: &str = "sources/language/all";
const SEEDS: &str = "sources/seeds";

/// Tras moverse las filas, cuánto se ignora un clic que no caiga en la fila bajo el puntero.
const CLICK_GRACE: Duration = Duration::from_millis(500);

/// Posición del addon y del stream dentro de su respuesta: identifica una fila aunque se mueva.
pub(crate) type RowId = (usize, usize);

pub(crate) fn row_key((addon, stream): RowId) -> String {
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
        // Con el consentimiento del motor encima, o en los filtros, no se le quita el foco.
        let on_top = input::last_dialog(cx) == Some(DIALOG)
            && ![LANGUAGES, SEEDS]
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

    /// La persona cambió el orden o el filtro: `rows` empieza de cero, sin fila que conservar.
    pub(crate) fn restart(&mut self, rows: Vec<RowId>, cx: &mut App) {
        *self = Self {
            rows,
            pointer: self.pointer,
            moves: input::moves(cx),
            ..Self::default()
        };
    }

    pub(crate) fn first(&self) -> Option<RowId> {
        self.rows.first().copied()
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
    Ready(Found),
}

/// Lo que respondieron los addons y sus filas ya ordenadas. Leer el texto de cada fuente es lo
/// caro de la lista, y se repinta con cada tecla y cada movimiento: se lee una sola vez.
pub(crate) struct Found {
    report: StreamsReport,
    rows: RefCell<Option<(SourcePrefs, Rc<[Source]>)>>,
}

impl From<StreamsReport> for Found {
    fn from(report: StreamsReport) -> Self {
        Self {
            report,
            rows: RefCell::default(),
        }
    }
}

impl std::ops::Deref for Found {
    type Target = StreamsReport;

    fn deref(&self) -> &StreamsReport {
        &self.report
    }
}

impl Found {
    /// La única forma de cambiar el informe: olvida las filas.
    pub(crate) fn edit(&mut self) -> &mut StreamsReport {
        self.rows.take();
        &mut self.report
    }

    /// Las fuentes que pasan el filtro, en orden.
    pub(crate) fn rows(&self, prefs: &SourcePrefs) -> Rc<[Source]> {
        let mut cached = self.rows.borrow_mut();
        if let Some((_, rows)) = cached.as_ref().filter(|(of, _)| of == prefs) {
            return rows.clone();
        }
        let ranked = self.report.ranked(prefs);
        let rows: Rc<[_]> = ranked.map(|(id, stream)| Source::new(id, stream)).collect();
        *cached = Some((prefs.clone(), rows.clone()));
        rows
    }

    pub(crate) fn ids(&self, prefs: &SourcePrefs) -> Vec<RowId> {
        self.rows(prefs).iter().map(|source| source.id).collect()
    }
}

/// Una fuente con los textos de su fila ya leídos.
pub(crate) struct Source {
    pub id: RowId,
    stream: Stream,
    key: SharedString,
    resolution: Option<SharedString>,
    size: Option<SharedString>,
    seeders: Option<SharedString>,
    audio: Option<SharedString>,
    subtitles: Option<SharedString>,
    addon: SharedString,
    version: SharedString,
    /// Lo que oye un lector de pantalla, con el motor de torrents apagado y encendido.
    names: [SharedString; 2],
}

impl Source {
    fn new(id: RowId, stream: &Stream) -> Self {
        let audio: Vec<_> = stream
            .languages()
            .iter()
            .map(|lang| lang.code().to_uppercase())
            .collect();
        Self {
            id,
            key: row_key(id).into(),
            resolution: resolution_label(stream.resolution()).map(Into::into),
            size: stream.size().map(|size| video_size(size).into()),
            seeders: (stream.seeders())
                .filter(|_| is_torrent(stream))
                .map(|seeders| seeders.to_string().into()),
            audio: (!audio.is_empty()).then(|| audio.join(" · ").into()),
            subtitles: (!stream.subtitles.is_empty()).then(|| languages(stream).into()),
            addon: stream.addon.clone().into(),
            version: version_of(stream).into(),
            names: [false, true].map(|engine_on| accessible_name(stream, engine_on).into()),
            stream: stream.clone(),
        }
    }
}

fn is_torrent(stream: &Stream) -> bool {
    matches!(stream.source, StreamSource::Torrent(_))
}

pub(crate) struct Panel<'a> {
    pub title: String,
    pub subject: &'static str,
    pub state: &'a StreamsState,
    pub prefs: SourcePrefs,
    /// Se ve el filtro de idiomas en lugar de la lista.
    pub choosing_languages: bool,
    pub scroll: &'a ScrollHandle,
    /// Falta algún addon por responder.
    pub searching: bool,
    pub anchor: Option<Anchor>,
    /// La lista ya se tocó: necesita sitio de sobra para mantener una fila donde estaba.
    pub touched: bool,
    pub engine: Engine,
    pub focused: Option<RowId>,
    pub pointed: Option<RowId>,
    pub waiting: bool,
    pub error: Option<&'a str>,
}

impl Panel<'_> {
    pub fn render(self, cx: &mut Context<MovieView>) -> gpui::AnyElement {
        if self.choosing_languages {
            let filter = self.language_filter(cx).into_any_element();
            return SidePanel {
                dialog: DIALOG,
                subject: self.title,
                title: "Idiomas de las fuentes",
                close_key: "sources/close",
            }
            .render(vec![filter], |view, cx| view.dismiss_sources(cx), cx);
        }
        // `any`: hay fuentes; `rows`: alguna pasa el filtro.
        let (any, rows) = match self.state {
            StreamsState::Ready(report) => (
                report.streams().next().is_some(),
                !report.rows(&self.prefs).is_empty(),
            ),
            _ => (false, false),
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
        if fixed || any {
            // El hueco está siempre, para que nada mueva la lista.
            content.push(self.controls(any, rows, cx).into_any_element());
        }
        content.push(body);
        if fixed {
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

    /// Filtro de idioma, orden por semillas y aviso de que faltan addons, en una línea fija.
    fn controls(&self, any: bool, rows: bool, cx: &mut Context<MovieView>) -> Div {
        let line = secondary()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .h(rems(2.))
            .whitespace_nowrap();
        if !any {
            return line;
        }
        let languages = match self.prefs.only.as_slice() {
            [] => "Todos los idiomas".to_owned(),
            [one] => one.name().to_owned(),
            [one, two] => format!("{}, {}", one.name(), two.name()),
            more => format!("{} idiomas", more.len()),
        };
        let (arrow, seeds) = if self.prefs.fewest_seeds_first {
            (icon::ARROW_UP, "Menos semillas")
        } else {
            (icon::ARROW_DOWN, "Más semillas")
        };
        let control = |id: &'static str, icon, label: String, name: String| {
            icon_text_button(id, icon, label, theme::surface_2(), theme::text())
                .flex_none()
                .role(gpui::accesskit::Role::Button)
                .aria_label(name)
        };
        line.child(input::clickable(
            control(
                "sources-languages",
                icon::SLIDERS,
                languages.clone(),
                format!("Filtrar por idioma: {languages}"),
            ),
            Spot::new(LANGUAGES).in_dialog(DIALOG),
            cx,
            |view, _, _, cx| view.choose_languages(cx),
        ))
        .child(input::clickable(
            control(
                "sources-seeds",
                arrow,
                seeds.into(),
                format!("Orden: {seeds} primero. Cambiar"),
            ),
            Spot::new(SEEDS).in_dialog(DIALOG),
            cx,
            |view, _, _, cx| {
                view.arrange(
                    |prefs| prefs.fewest_seeds_first = !prefs.fewest_seeds_first,
                    cx,
                );
            },
        ))
        .when(self.searching && rows, |line| {
            line.child(
                div()
                    .debug_selector(|| "sources-more".into())
                    .min_w_0()
                    .truncate()
                    .child("Buscando más…"),
            )
        })
    }

    /// Los idiomas que se muestran, a la vez los que se quieran; se recuerdan (HU-58).
    fn language_filter(&self, cx: &mut Context<MovieView>) -> Div {
        let only = &self.prefs.only;
        let all = input::clickable(
            chip("sources-language-all", "Todos".into(), only.is_empty()),
            Spot::new(ALL_LANGUAGES).in_dialog(DIALOG),
            cx,
            |view, _, _, cx| view.arrange(|prefs| prefs.only.clear(), cx),
        );
        let each = Language::ALL.map(|lang| {
            let code = lang.code();
            input::clickable(
                chip(
                    format!("sources-language-{code}"),
                    lang.name().into(),
                    only.contains(&lang),
                ),
                Spot::new(format!("sources/language/{code}")).in_dialog(DIALOG),
                cx,
                move |view, _, _, cx| {
                    view.arrange(
                        |prefs| match prefs.only.iter().position(|&l| l == lang) {
                            Some(at) => {
                                prefs.only.remove(at);
                            }
                            None => prefs.only.push(lang),
                        },
                        cx,
                    );
                },
            )
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_4()
            .child(secondary().child(
                "Se aplica a todos los títulos de tu perfil. Las fuentes que no dicen su idioma solo se ven con «Todos».",
            ))
            .child(div().flex().flex_wrap().gap_1().child(all).children(each))
            .child(input::clickable(
                button("sources-languages-done", "Listo", theme::selection_fill())
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Listo"),
                Spot::new("sources/languages-done").in_dialog(DIALOG),
                cx,
                |view, _, _, cx| view.dismiss_sources(cx),
            ))
    }

    /// Un solo aviso del motor apagado en la cabecera, con su botón; de alto fijo porque el
    /// consentimiento y la activación cambian su texto y la lista no debe moverse.
    fn engine_slot(&self, cx: &mut Context<MovieView>) -> Option<Div> {
        let slot = div()
            .flex()
            .flex_shrink_0()
            .h(rems(2.25))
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
            StreamsState::Ready(report) => row.and_then(|row| {
                report
                    .rows(&self.prefs)
                    .iter()
                    .find(|source| source.id == row)
                    .map(|source| full_text(&source.stream))
            }),
            _ => None,
        };
        secondary()
            .id("sources-detail")
            .debug_selector(|| "sources-detail".into())
            .flex_shrink_0()
            .h(rems(4.75))
            .overflow_y_scroll()
            .text_xs()
            .children(text.map(SharedString::from))
    }

    fn list(&self, report: &Found, cx: &mut Context<MovieView>) -> AnyElement {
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
        let sources = report.rows(&self.prefs);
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
            .gap_1p5()
            .children(connection_line(report).map(|line| secondary().child(line)))
            .children(sources.iter().enumerate().map(|(i, source)| {
                let id = source.id;
                let spot = Spot::new(source.key.clone())
                    .in_dialog(DIALOG)
                    .in_list(self.scroll, i + lead(report));
                let chosen = sources.clone();
                let row = row(source, self.engine == Engine::On).on_hover(cx.listener(
                    move |view, hovered: &bool, _, cx| {
                        view.listing.point(id, *hovered);
                        cx.notify();
                    },
                ));
                let row = input::clickable(
                    row,
                    if i == 0 { spot.initial() } else { spot },
                    cx,
                    move |view, event, window, cx| {
                        let now = cx.background_executor().now();
                        if !view.listing.stale_click(event, id, now) {
                            view.play(&chosen[i].stream, window, cx);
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
            .when(sources.is_empty(), |list| {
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
        if report.streams().next().is_some() {
            let names: Vec<_> = self.prefs.only.iter().map(|lang| lang.name()).collect();
            return div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .debug_selector(|| "sources-filtered".into())
                        .child(format!(
                            "Ninguna fuente dice estar en estos idiomas: {}.",
                            names.join(", ")
                        )),
                )
                .child(input::clickable(
                    button(
                        "sources-every-language",
                        "Ver todos los idiomas",
                        theme::selection_fill(),
                    )
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Ver todos los idiomas"),
                    Spot::new("sources/every-language")
                        .in_dialog(DIALOG)
                        .initial(),
                    cx,
                    |view, _, _, cx| view.show_every_language(cx),
                ));
        }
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

/// Dos líneas de alto fijo: resolución en su columna; tamaño, semillas, idiomas y addon; y la
/// versión.
fn row(source: &Source, engine_on: bool) -> gpui::Stateful<Div> {
    let (addon, n) = source.id;
    let torrent = is_torrent(&source.stream);
    let fact = |data: &'static [u8], text: SharedString| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(glyph(data, theme::text_secondary()).size_3p5())
            .child(text)
    };
    let facts = div()
        .flex()
        .items_center()
        .gap_3()
        .text_sm()
        .whitespace_nowrap()
        .overflow_hidden()
        .children(source.size.clone().map(|size| {
            div()
                .debug_selector(move || format!("source-size-{addon}-{n}"))
                .flex_none()
                .child(size)
        }))
        .children(source.seeders.clone().map(|seeders| {
            fact(icon::USERS, seeders).debug_selector(move || format!("source-seeds-{addon}-{n}"))
        }))
        .children(source.audio.clone().map(|audio| {
            fact(icon::VOLUME, audio).debug_selector(move || format!("source-audio-{addon}-{n}"))
        }))
        .children(source.subtitles.clone().map(|subtitles| {
            fact(icon::CAPTIONS, subtitles)
                .debug_selector(move || format!("source-subtitles-{addon}-{n}"))
        }))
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
                .child(source.addon.clone()),
        );
    theme::pointer(div().id(source.key.clone()))
        .debug_selector(move || format!("source-{addon}-{n}"))
        .role(gpui::accesskit::Role::Button)
        .aria_label(source.names[usize::from(engine_on)].clone())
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
                .children(source.resolution.clone()),
        )
        .child(
            div().flex_1().min_w_0().child(facts).child(
                div()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .truncate()
                    .child(source.version.clone()),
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
fn accessible_name(stream: &Stream, engine_on: bool) -> String {
    let torrent = is_torrent(stream);
    let action = if torrent && !engine_on {
        "Activar motor para ver"
    } else {
        "Reproducir"
    };
    let audio: Vec<_> = stream.languages().into_iter().map(Language::name).collect();
    [
        Some(action.to_owned()),
        resolution_label(stream.resolution()),
        stream.size().map(video_size),
        stream.seeders().filter(|_| torrent).map(seeds_text),
        (!audio.is_empty()).then(|| format!("audio {}", audio.join(" · "))),
        Some(stream.addon.clone()),
        (!stream.subtitles.is_empty()).then(|| format!("subtítulos {}", languages(stream))),
        Some(version_of(stream)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ")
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
        assert_eq!(
            accessible_name(&stream, false),
            "Activar motor para ver, 4K, 2.1 GB, 45 semillas, Prueba, Versión.larga.mkv"
        );
        stream.description = "Versión.larga.mkv\n🇪🇸 / 🇯🇵".into();
        assert_eq!(
            accessible_name(&stream, true),
            "Reproducir, 4K, audio Español · Japonés, Prueba, Versión.larga.mkv"
        );
        stream.description = String::new();
        stream.name = String::new();
        assert_eq!(
            accessible_name(&stream, true),
            "Reproducir, Prueba, Fuente sin nombre"
        );
    }
}
