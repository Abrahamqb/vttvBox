//! Diálogo de fuentes de una película o un episodio (HU-17). Las fuentes llegan addon a addon
//! sin que la lista salte bajo la persona (HU-45, AD-80).

use crate::input::{self, Spot, nav::Dir};
use crate::movie_view::MovieView;
use crate::movie_view::checks::{self, Check, FileKey};
use crate::movie_view::labels::{self, Label};
use crate::theme;
use crate::torrent_panel::Engine;
use crate::widgets::button::{RING_ROOM, button, confirm_button, icon_button};
use crate::widgets::icon::{self, glyph};
use crate::widgets::row::fading_row;
use crate::widgets::selectable::tab_chip;
use crate::widgets::side_panel::SidePanel;
use application::{Connection, SourceTab, StreamsReport, audio_languages};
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
/// Pestañas de idioma sobre la lista (CA-66.1).
const TABS: &str = "sources/tab/";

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

pub(crate) fn tab_key(tab: SourceTab) -> String {
    match tab {
        SourceTab::All => format!("{TABS}all"),
        SourceTab::Language(language) => format!("{TABS}{}", language.code()),
    }
}

/// Si el texto no dice todo el audio que trae: nada, o «multi audio».
pub(crate) fn unsaid(stream: &Stream) -> bool {
    stream.many_dubs() || stream.languages().is_empty()
}

/// Si la fila lleva el botón de comprobar (CA-65.2).
fn checkable(stream: &Stream, state: Option<&Check>) -> bool {
    matches!(stream.source, StreamSource::Torrent(_))
        && !matches!(state, Some(Check::Known(_)))
        && unsaid(stream)
}

/// Lo que la lista pintó la última vez, para que no salte al llegar más fuentes (AD-80).
#[derive(Default)]
pub(crate) struct Listing {
    rows: Vec<RowId>,
    /// Hijo de la lista que ocupaba cada fila: entre los dos grupos hay textos.
    slots: Vec<usize>,
    /// Se decía que ninguna es del idioma de la pestaña: esa línea también mueve filas.
    notice: bool,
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
    /// La persona cambió de pestaña: lo siguiente es una lista nueva, y un clic recién movidas las
    /// filas no cuenta.
    pub(crate) fn reorder(&mut self, now: Instant) {
        *self = Self {
            moved_at: Some(now),
            ..Self::default()
        };
    }

    /// Se llama antes de pintar `rows`, con las medidas del fotograma anterior todavía en
    /// `scroll`; `slots` es el hijo de la lista que ocupa cada una.
    pub(crate) fn sync(
        &mut self,
        rows: Vec<RowId>,
        (slots, notice): (Vec<usize>, bool),
        scroll: &ScrollHandle,
        window: &Window,
        cx: &mut App,
    ) -> Option<Anchor> {
        let pointer = window.mouse_position();
        let opened_at = *self.pointer.get_or_insert(pointer);
        if self.rows == rows && self.slots == slots && self.notice == notice {
            return None;
        }
        let same_notice = self.notice == notice;
        self.notice = notice;
        // Con el consentimiento del motor encima, o en una pestaña, no se quita el foco.
        let on_top = input::last_dialog(cx) == Some(DIALOG)
            && !input::focused(window, cx).is_some_and(|key| key.starts_with(TABS));
        let first = rows.first().filter(|_| on_top && self.rows != rows);
        if self.rows.is_empty() {
            self.moves = input::moves(cx);
            if let Some(&first) = first {
                input::refocus(row_key(first), cx);
            }
            (self.rows, self.slots) = (rows, slots);
            return None;
        }
        let view = scroll.bounds();
        let offset = scroll.offset().y;
        let on_screen = |i: usize| {
            let mut bounds = scroll.bounds_for_item(self.slots[i])?;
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
            // Ni el que se fue a otra pestaña.
            let visible = |i: usize| {
                on_screen(i)
                    .is_some_and(|row| row.bottom() > view.top() && row.top() < view.bottom())
            };
            let stays = |&i: &usize| rows.contains(&self.rows[i]);
            hovered
                .filter(stays)
                .or(focused.filter(|&i| visible(i)).filter(stays))
                .or_else(|| old.clone().find(|&i| visible(i) && stays(&i)))
                .and_then(|i| {
                    Some(Anchor {
                        row: self.rows[i],
                        y: on_screen(i)?.top() - view.top(),
                    })
                })
        } else {
            if let Some(&first) = first {
                input::refocus(row_key(first), cx);
            }
            None
        };
        self.hovered = hovered.map(|i| self.rows[i]);
        if !(same_notice && rows.starts_with(&self.rows) && slots.starts_with(&self.slots)) {
            self.moved_at = Some(cx.background_executor().now());
        }
        (self.rows, self.slots) = (rows, slots);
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
    Ready(Found),
}

impl StreamsState {
    /// Cambió algo de lo comprobado: las filas se vuelven a leer.
    pub(crate) fn forget(&mut self) {
        if let Self::Ready(found) = self {
            found.table = None;
        }
    }
}

/// Lo que respondieron los addons y sus filas. Leer el texto de cada fuente es lo caro de la
/// lista, y se repinta con cada tecla y cada movimiento: se lee una vez por informe o
/// comprobación.
pub(crate) struct Found {
    pub(crate) report: StreamsReport,
    table: Option<(TableKey, Rc<Table>)>,
}

impl From<StreamsReport> for Found {
    fn from(report: StreamsReport) -> Self {
        Self {
            report,
            table: None,
        }
    }
}

/// De qué depende la tabla además del informe y de lo comprobado.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct TableKey {
    pub tab: SourceTab,
    /// Idioma de audio del perfil.
    pub profile: Option<Language>,
    /// Idioma original del título (HU-62).
    pub original: Option<Language>,
    /// Idioma de subtítulos del perfil.
    pub subtitles: Option<Language>,
    /// Lo del idioma está encendido en Configuración (HU-61).
    pub languages: bool,
}

/// Las filas de la pestaña elegida y las cuentas de las pestañas.
#[derive(Default)]
pub(crate) struct Table {
    /// Primero las de la pestaña y, detrás, las que no dicen su idioma.
    pub rows: Vec<Source>,
    /// Cuántas son de la pestaña.
    pub shown: usize,
    /// Todas las fuentes, se vean o no.
    pub total: usize,
    /// Idiomas que declara alguna, de más a menos fuentes.
    pub counts: Vec<(Language, usize)>,
    /// Las del idioma del perfil y del de la pestaña, que pueden no declararse tal cual.
    own: Vec<(Language, usize)>,
}

impl Table {
    fn count(&self, tab: SourceTab) -> usize {
        match tab {
            SourceTab::All => self.total,
            SourceTab::Language(language) => (self.own.iter().chain(&self.counts))
                .find(|(of, _)| *of == language)
                .map_or(0, |&(_, count)| count),
        }
    }

    /// El idioma de la pestaña si, ya con todas las respuestas, ninguna fuente lo trae
    /// (CA-66.4).
    pub(crate) fn none_in(&self, tab: SourceTab, searching: bool) -> Option<Language> {
        match tab {
            SourceTab::Language(language) if !searching && self.shown == 0 && self.total > 0 => {
                Some(language)
            }
            _ => None,
        }
    }

    /// El hijo de la lista que ocupa cada fila: `lead` van antes y, entre los dos grupos, uno
    /// con el aviso de `notice` y el título.
    pub(crate) fn slots(&self, lead: usize, notice: bool) -> Vec<usize> {
        let between = usize::from(notice || self.shown < self.rows.len());
        (0..self.rows.len())
            .map(|i| lead + i + if i < self.shown { 0 } else { between })
            .collect()
    }
}

impl Found {
    pub(crate) fn edit(&mut self) -> &mut StreamsReport {
        self.table = None;
        &mut self.report
    }

    pub(crate) fn table(&mut self, key: TableKey, checks: &HashMap<FileKey, Check>) -> Rc<Table> {
        if let Some((of, table)) = &self.table
            && *of == key
        {
            return table.clone();
        }
        let report = &self.report;
        let known = |stream: &Stream| checks::known(checks, stream);
        let rows = report.in_tab(key.tab, &known);
        let counts = if key.languages {
            report.language_counts(&known)
        } else {
            Vec::new()
        };
        let tab = match key.tab {
            SourceTab::Language(language) => Some(language),
            SourceTab::All => None,
        };
        let own = [key.profile, tab]
            .into_iter()
            .flatten()
            .map(|language| {
                let rows = report.in_tab(SourceTab::Language(language), &known);
                (language, rows.shown.len())
            })
            .collect();
        let table = Rc::new(Table {
            shown: rows.shown.len(),
            total: report.streams().count(),
            counts,
            own,
            rows: rows
                .shown
                .into_iter()
                .chain(rows.unknown)
                .map(|(id, stream)| Source::new(id, stream, checks::state(checks, stream), key))
                .collect(),
        });
        self.table = Some((key, table.clone()));
        table
    }
}

/// Las pestañas y sus cuentas (CA-66.1): el idioma del perfil, «Todas» y los demás en el orden
/// en que aparecieron. La elegida sale aunque este título no la traiga.
pub(crate) fn tabs(
    profile: Option<Language>,
    others: &[Language],
    chosen: SourceTab,
    table: &Table,
) -> Vec<(SourceTab, Option<usize>)> {
    let mut tabs: Vec<_> = profile
        .map(SourceTab::Language)
        .into_iter()
        .chain([SourceTab::All])
        .chain(
            others
                .iter()
                .filter(|&&language| Some(language) != profile)
                .map(|&language| SourceTab::Language(language)),
        )
        .collect();
    if !tabs.contains(&chosen) {
        tabs.push(chosen);
    }
    tabs.into_iter()
        .map(|tab| (tab, (table.total > 0).then(|| table.count(tab))))
        .collect()
}

/// Una fuente con los textos de su fila ya leídos.
pub(crate) struct Source {
    pub id: RowId,
    pub stream: Stream,
    resolution: Option<String>,
    size: Option<String>,
    seeders: Option<u32>,
    version: String,
    audio: Option<Label>,
    /// Cómo va la comprobación y, si no dejó ningún idioma que decir, en qué quedó.
    note: Option<&'static str>,
    /// Lo que se ve de los subtítulos y lo que se oye.
    subtitles: Option<(String, String)>,
    /// Lleva el botón de comprobar cuando el motor está encendido.
    pub checkable: bool,
    checking: bool,
}

impl Source {
    fn new(id: RowId, stream: &Stream, state: Option<&Check>, key: TableKey) -> Self {
        let torrent = matches!(stream.source, StreamSource::Torrent(_));
        let checked = match state {
            Some(Check::Known(found)) => Some(found),
            _ => None,
        };
        let (audio, subtitles) = if key.languages {
            let found = audio_languages(stream, checked.map(|found| found.audio.clone()));
            let wanted = match key.tab {
                SourceTab::Language(language) => Some(language),
                SourceTab::All => key.profile,
            };
            let video = checked.and_then(|found| found.subtitles.as_deref());
            (
                labels::audio(&found, wanted, key.original),
                labels::subtitles(video, stream, key.subtitles)
                    .map(|label| (label.text, label.spoken)),
            )
        } else {
            // Como antes de lo del idioma: solo los que ofrece el addon (CA-61.2).
            let external = (!stream.subtitles.is_empty()).then(|| languages(stream));
            (
                None,
                external.map(|found| (found.clone(), format!("subtítulos {found}"))),
            )
        };
        // Una «multi audio» dice su idioma y aun así se comprueba (CA-65.3).
        let note = state
            .filter(|_| key.languages && (audio.is_none() || checked.is_none()))
            .map(check_note);
        Self {
            id,
            resolution: resolution_label(stream.resolution()),
            size: stream.size().map(video_size),
            seeders: stream.seeders().filter(|_| torrent),
            version: version_of(stream),
            audio,
            note,
            subtitles,
            checkable: key.languages && checkable(stream, state),
            checking: state == Some(&Check::Checking),
            stream: stream.clone(),
        }
    }
}

pub(crate) struct Panel<'a> {
    pub title: String,
    pub subject: &'static str,
    pub state: &'a StreamsState,
    /// Las filas de `state`; vacía mientras no hay informe.
    pub table: Rc<Table>,
    /// Sin ellas no hay fila de pestañas (CA-66.12).
    pub tabs: Vec<(SourceTab, Option<usize>)>,
    pub tab: SourceTab,
    pub tabs_scroll: &'a ScrollHandle,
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
        let rows = self.table.total > 0;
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
            StreamsState::Ready(found) => self.list(&found.report, cx).into_any_element(),
        };
        let mut content = Vec::new();
        content.extend(
            fixed
                .then(|| self.engine_slot(cx))
                .flatten()
                .map(IntoElement::into_any_element),
        );
        content.extend(self.error.map(|error| error_box(error).into_any_element()));
        content
            .extend((fixed && !self.tabs.is_empty()).then(|| self.tab_row(cx).into_any_element()));
        content.push(body);
        if fixed {
            content.push(self.detail(cx).into_any_element());
        }
        SidePanel {
            dialog: DIALOG,
            subject: self.title,
            title: "Elegir fuente",
            close_key: "sources/close",
            note: (self.searching && rows).then_some("Buscando más fuentes…"),
        }
        .render(
            // Más juntos que en otros paneles, para que quepan las filas con las pestañas.
            vec![
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(content)
                    .into_any_element(),
            ],
            |view, cx| view.dismiss_sources(cx),
            cx,
        )
    }

    /// La fila de pestañas, de alto fijo como la de géneros.
    fn tab_row(&self, cx: &mut Context<MovieView>) -> Div {
        let first = self.table.rows.first().map(|source| row_key(source.id));
        let chips = self.tabs.iter().enumerate().map(|(i, &(tab, count))| {
            let key = tab_key(tab);
            let label = match tab {
                SourceTab::All => "Todas",
                SourceTab::Language(language) => language.name().unwrap_or("Otro idioma"),
            };
            let mut spot = Spot::new(key.clone())
                .in_dialog(DIALOG)
                .in_list(self.tabs_scroll, i);
            if let Some(first) = &first {
                spot = spot.toward(Dir::Down, first.clone());
            }
            let selector = key.clone();
            let chip = tab_chip(
                SharedString::from(key),
                label.to_owned(),
                count,
                tab == self.tab,
            )
            .flex_shrink_0()
            // La fila ya separa sus elementos: así quedan como los demás filtros.
            .mr(px(-8.))
            .debug_selector(move || selector.clone());
            input::clickable(chip, spot, cx, move |view, _, _, cx| {
                view.choose_tab(tab, cx)
            })
            .into_any_element()
        });
        let chips: Vec<_> = chips.collect();
        div()
            .debug_selector(|| "sources-tabs".into())
            .flex()
            .flex_col()
            .flex_shrink_0()
            .justify_center()
            .h(rems(2.75))
            .mx(px(-RING_ROOM))
            .child(fading_row(
                "sources-tabs",
                self.tabs_scroll,
                theme::surface_color(),
                chips,
            ))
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
                    button("sources-engine-on", "Activar", theme::surface_2())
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
        let text = row.and_then(|row| {
            let source = self.table.rows.iter().find(|source| source.id == row)?;
            Some(full_text(&source.stream))
        });
        secondary()
            .id("sources-detail")
            .debug_selector(|| "sources-detail".into())
            .flex_shrink_0()
            // Dos líneas; el resto del texto se alcanza desplazando.
            .h(rems(2.5))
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
                    confirm_button("sources-addons", "Ir a Addons")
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
        let notice = self.table.none_in(self.tab, self.searching);
        let slots = self.table.slots(lead(report), notice.is_some());
        let mut shown: Vec<_> = (self.table.rows.iter().zip(slots).enumerate())
            .map(|(i, (source, slot))| self.source_row(i == 0, slot, source, &anchored, cx))
            .collect();
        let unknown = shown.split_off(self.table.shown);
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
            .children(shown)
            .children(
                (notice.is_some() || !unknown.is_empty())
                    .then(|| between(notice, !unknown.is_empty())),
            )
            .children(unknown)
            .when(self.table.total == 0, |list| {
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

    /// La fila de `source`, que es el hijo `slot` de la lista.
    fn source_row(
        &self,
        first: bool,
        slot: usize,
        source: &Source,
        anchored: &Rc<Cell<Option<LayoutId>>>,
        cx: &mut Context<MovieView>,
    ) -> AnyElement {
        let id = source.id;
        // Arriba desde la primera fila se vuelve a la pestaña elegida.
        let up = (first && !self.tabs.is_empty()).then(|| tab_key(self.tab));
        let spot = |key: String| {
            let spot = Spot::new(key).in_dialog(DIALOG).in_list(self.scroll, slot);
            match &up {
                Some(tab) => spot.toward(Dir::Up, tab.clone()),
                None => spot,
            }
        };
        let check = self.check_button(source).map(|button| {
            let file = match &source.stream.source {
                StreamSource::Torrent(file) => Some(file.clone()),
                StreamSource::Url(_) => None,
            };
            input::clickable(
                button,
                spot(check_key(id)),
                cx,
                move |view, event, _, cx| {
                    // Pulsarlo no reproduce.
                    cx.stop_propagation();
                    let now = cx.background_executor().now();
                    if !view.listing.stale_click(event, id, now)
                        && let Some(file) = file.clone()
                    {
                        view.check(file, cx);
                    }
                },
            )
        });
        let row_spot = spot(row_key(id));
        let chosen = source.stream.clone();
        let row = row(source, self.engine == Engine::On)
            .children(check)
            .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
                view.listing.point(id, *hovered);
                cx.notify();
            }));
        let row = input::clickable(
            row,
            if first { row_spot.initial() } else { row_spot },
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
    }

    fn check_button(&self, source: &Source) -> Option<gpui::Stateful<Div>> {
        (self.engine == Engine::On && source.checkable).then(|| {
            let key = check_key(source.id);
            let tint = if source.checking {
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

/// Entre los dos grupos, sin foco: que ninguna es del idioma de la pestaña y el título de las que
/// no dicen el suyo (CA-66.4).
fn between(none_in: Option<Language>, unknown: bool) -> Div {
    let notice = none_in.map(|language| {
        let name = language
            .name()
            .map_or_else(|| "ese idioma".into(), str::to_lowercase);
        div()
            .debug_selector(|| "sources-no-language".into())
            .child(format!("Ninguna en {name} por ahora."))
    });
    let heading = unknown.then(|| {
        div()
            .debug_selector(|| "sources-unknown".into())
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::text())
            .child("No dicen su idioma")
    });
    // En una sola línea: con dos, a 1280 × 720 no caben seis fuentes (CA-52.3).
    secondary()
        .flex()
        .flex_wrap()
        .justify_between()
        .gap_x_4()
        .flex_shrink_0()
        .py_1()
        .children(heading)
        .children(notice)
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

/// Dos líneas de alto fijo: resolución en su columna; el nombre de la versión; y sus datos con el
/// addon al final (CA-70.5).
fn row(source: &Source, engine_on: bool) -> gpui::Stateful<Div> {
    let (addon, n) = source.id;
    let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
    let fact = |data: &'static [u8], text: String| {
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
        .gap_2()
        .text_sm()
        .whitespace_nowrap()
        .text_color(theme::text_secondary())
        .children(source.size.clone().map(|size| {
            div()
                .debug_selector(move || format!("source-size-{addon}-{n}"))
                .flex_none()
                .child(size)
        }))
        .children(source.seeders.map(|seeders| {
            fact(icon::USERS, seeders.to_string())
                .debug_selector(move || format!("source-seeds-{addon}-{n}"))
        }))
        .children(source.audio.as_ref().map(|audio| {
            let data = if audio.dubbed {
                icon::MIC
            } else {
                icon::VOLUME
            };
            fact(data, audio.text.clone())
                .text_color(theme::text())
                .debug_selector(move || format!("source-audio-{addon}-{n}"))
        }))
        .children(source.note.map(|note| {
            fact(icon::VOLUME, note.to_owned())
                .text_color(theme::text_secondary())
                .debug_selector(move || format!("source-check-{addon}-{n}"))
        }))
        .children(source.subtitles.as_ref().map(|(text, _)| {
            fact(icon::CAPTIONS, text.clone())
                .text_color(theme::text())
                .debug_selector(move || format!("source-subtitles-{addon}-{n}"))
        }))
        .when(torrent && !engine_on, |line| {
            line.child(
                div()
                    .debug_selector(move || format!("source-torrent-{addon}-{n}"))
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
                .child(source.stream.addon.clone()),
        );
    theme::pointer(div().id(SharedString::from(row_key((addon, n)))))
        .debug_selector(move || format!("source-{addon}-{n}"))
        .role(gpui::accesskit::Role::Button)
        .aria_label(accessible_name(source, engine_on))
        .flex()
        .flex_shrink_0()
        .h(rems(3.5))
        .items_center()
        .gap_2()
        .px_2p5()
        .rounded_md()
        .bg(theme::surface_2())
        .child(
            div()
                .w(rems(4.))
                .flex_none()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .children(source.resolution.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(div().truncate().child(source.version.clone()))
                .child(facts),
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

/// Lo que oye un lector de pantalla: los mismos datos que se ven en la fila, enteros.
fn accessible_name(source: &Source, engine_on: bool) -> String {
    let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
    let action = if torrent && !engine_on {
        "Activar motor para ver"
    } else {
        "Reproducir"
    };
    [
        Some(action.to_owned()),
        source.resolution.clone(),
        source.size.clone(),
        source.seeders.map(seeds_text),
        source.audio.as_ref().map(|audio| audio.spoken.clone()),
        source.note.map(str::to_lowercase),
        Some(source.stream.addon.clone()),
        source.subtitles.as_ref().map(|(_, spoken)| spoken.clone()),
        Some(source.version.clone()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ")
}

/// Lo que dice la fila de una comprobación sin idioma que mostrar (CA-65.3).
fn check_note(check: &Check) -> &'static str {
    match check {
        Check::Checking => "Comprobando…",
        Check::Failed => "No se pudo comprobar",
        Check::Known(_) => "Idioma sin indicar",
    }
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

/// El texto tal como lo declara el addon, sin recortar. Primero la descripción, que lleva el
/// nombre del archivo: el del stream repite el addon y la calidad de la fila.
fn full_text(stream: &Stream) -> String {
    let parts = [stream.description.trim(), stream.name.trim()];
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
        let key = TableKey {
            tab: SourceTab::All,
            profile: None,
            original: Some(Language::English),
            subtitles: None,
            languages: true,
        };
        let name = |stream: &Stream, state: Option<&Check>, engine_on| {
            accessible_name(&Source::new((0, 0), stream, state, key), engine_on)
        };
        assert_eq!(
            name(&stream, None, false),
            "Activar motor para ver, 4K, 2.1 GB, 45 semillas, Prueba, Versión.larga.mkv"
        );
        assert!(name(&stream, Some(&Check::Failed), true).contains("no se pudo comprobar, Prueba"));
        stream.description = "Latino\nSubs: Spanish".into();
        assert!(
            name(&stream, None, true)
                .contains("doblada al español latino, Prueba, subtítulos en español")
        );
        // La pestaña manda sobre el perfil: en la de inglés, el original no es un doblaje.
        stream.description = "English Latino".into();
        for (tab, expected) in [
            (SourceTab::Language(Language::English), "EN"),
            (SourceTab::All, "Doblada ES-MX"),
        ] {
            let key = TableKey {
                tab,
                profile: Some(Language::SpanishLatam),
                ..key
            };
            let audio = Source::new((0, 0), &stream, None, key).audio.unwrap();
            assert_eq!(audio.text, expected);
        }
        stream.description = String::new();
        stream.name = String::new();
        assert_eq!(
            name(&stream, None, true),
            "Reproducir, Prueba, Fuente sin nombre"
        );
    }
}
