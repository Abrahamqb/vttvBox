//! Diálogo de fuentes de una película o un episodio (HU-17). Las fuentes llegan addon a addon
//! sin que la lista salte bajo la persona (HU-45, AD-80).

use crate::input::{self, Spot, nav::Dir};
use crate::movie_view::MovieView;
use crate::movie_view::checks::{self, Check, Checks, Link};
use crate::movie_view::labels::{self, Label};
use crate::theme;
use crate::torrent_panel::Engine;
use crate::widgets::button::{button, confirm_button, icon_button, icon_text_button};
use crate::widgets::icon::{self, glyph};
use crate::widgets::selectable::marked;
use crate::widgets::side_panel::SidePanel;
use application::{Connection, ReadSource, ReadSources, SourceTab, StreamsReport, TabSources};
use domain::{Language, Stream, StreamSource};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Element, ElementId, FontWeight,
    GlobalElementId, InspectorElementId, LayoutId, Pixels, Point, ScrollHandle, SharedString,
    Window, canvas, div, point, prelude::*, px, rems,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Nombre del diálogo de fuentes.
pub(crate) const DIALOG: &str = "sources";
/// Botón que lo abre, al que vuelve el foco.
pub(crate) const TRIGGER: &str = "movie/play";
/// Idiomas de la lista (CA-66.1) y el botón que los abre.
const TABS: &str = "sources/tab/";
/// Botón que abre el menú de idiomas.
pub(crate) const OPEN_TABS: &str = "sources/tab/open";
/// Alto de una fila y separación entre ellas, en rem.
const ROW: f32 = 3.5;
const ROW_GAP: f32 = 0.375;
/// Filas pintadas de más por arriba y por abajo de lo que se ve: la flecha llega a la contigua, y
/// absorben los textos que hay entre filas.
const OVERDRAW: usize = 4;

/// Tras moverse las filas, cuánto se ignora un clic que no caiga en la fila bajo el puntero.
pub(crate) const CLICK_GRACE: Duration = Duration::from_millis(500);

/// Posición del addon y del stream dentro de su respuesta: identifica una fila aunque se mueva.
pub(crate) type RowId = (usize, usize);

/// Clave de foco de una fila.
pub(crate) fn row_key((addon, stream): RowId) -> String {
    format!("sources/row/{addon}-{stream}")
}

/// Botón «Comprobar idioma» de una fila.
pub(crate) fn check_key((addon, stream): RowId) -> String {
    format!("sources/check/{addon}-{stream}")
}

/// La opción de un idioma o, sin él, «Todas».
pub(crate) fn tab_key(language: Option<Language>) -> String {
    match language {
        None => format!("{TABS}all"),
        Some(language) => format!("{TABS}{}", language.code()),
    }
}

fn language_name(language: Language) -> &'static str {
    language.name().unwrap_or("Otro idioma")
}

/// Las filas que se ven, contadas desde `top` píxeles del principio de la lista.
fn in_view(top: f32, height: f32, rem: f32) -> std::ops::Range<usize> {
    let pitch = (ROW + ROW_GAP) * rem;
    let top = top.max(0.);
    (top / pitch).floor() as usize..((top + height) / pitch).ceil() as usize
}

/// Si el texto no dice todo el audio que trae: nada, o «multi audio».
pub(crate) fn unsaid(stream: &Stream) -> bool {
    stream.many_dubs() || stream.languages().is_empty()
}

/// Si la fila lleva el botón de comprobar (CA-65.2).
fn checkable(source: &ReadSource, state: Option<&Check>) -> bool {
    matches!(source.stream.source, StreamSource::Torrent(_))
        && !matches!(state, Some(Check::Known(_)))
        && source.unsaid()
}

/// Lo que la lista pintó la última vez, para que no salte al llegar más fuentes (AD-80).
#[derive(Default)]
pub(crate) struct Listing {
    rows: Vec<RowId>,
    /// Hijo de la lista que ocupaba cada fila: entre los dos grupos hay textos.
    slots: Vec<usize>,
    /// Se decía que ninguna es del idioma de la pestaña: esa línea también mueve filas.
    notice: bool,
    /// Las que no habían respondido.
    failed: Vec<RowId>,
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
    /// `scroll`; `slots` es el hijo de la lista que ocupa cada una, y `failed`, las que no
    /// respondieron. Con `covered`, los idiomas
    /// están en su lugar y el foco no se toca.
    pub(crate) fn sync(
        &mut self,
        rows: Vec<RowId>,
        (slots, notice, failed): (Vec<usize>, bool, Vec<RowId>),
        scroll: &ScrollHandle,
        covered: bool,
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
        let had_failed = std::mem::replace(&mut self.failed, failed);
        // Con el consentimiento del motor encima, o en una pestaña, no se quita el foco.
        let on_top = !covered
            && input::last_dialog(cx) == Some(DIALOG)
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
            // La que se acaba de apartar tampoco: seguirla movería la lista (CA-122.5).
            let stays = |&i: &usize| {
                let row = &self.rows[i];
                rows.contains(row) && (!self.failed.contains(row) || had_failed.contains(row))
            };
            if on_top
                && let Some(i) = focused.filter(|i| !stays(i))
                && let Some(next) = (i + 1..self.rows.len()).chain((0..i).rev()).find(stays)
            {
                input::refocus(row_key(self.rows[next]), cx);
            }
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

    /// Si la persona ya tocó la lista: entonces la fila que mira no se mueve al llegar más.
    pub(crate) fn touched(&self) -> bool {
        self.touched
    }

    /// Fila bajo el puntero.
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

/// En qué punto está la búsqueda de fuentes.
pub(crate) enum StreamsState {
    /// Buscando, sin ninguna respuesta todavía.
    Loading,
    /// No se pudo buscar.
    Failed {
        /// Texto que se muestra.
        message: String,
        /// Si sirve de algo reintentar.
        retryable: bool,
    },
    /// Con respuestas, aunque falten addons.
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
/// lista: se lee una vez por informe. Las filas se rehacen además con cada comprobación.
pub(crate) struct Found {
    /// Respuestas de los addons hasta ahora.
    pub(crate) report: StreamsReport,
    read: Option<ReadSources>,
    table: Option<(TableKey, Rc<Table>)>,
}

impl From<StreamsReport> for Found {
    fn from(report: StreamsReport) -> Self {
        Self {
            report,
            read: None,
            table: None,
        }
    }
}

/// De qué depende la tabla además del informe y de lo comprobado.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct TableKey {
    /// Idiomas elegidos.
    pub tab: SourceTab,
    /// Idioma de audio del perfil.
    pub profile: Option<Language>,
    /// Idioma original del título (HU-62).
    pub original: Option<Language>,
    /// Idioma de subtítulos del perfil.
    pub subtitles: Option<Language>,
    /// Lo del idioma está encendido en Configuración (HU-61).
    pub languages: bool,
    /// La fuente que va la primera (HU-75).
    pub last: Option<Remembered>,
    /// Las que no respondieron van al final de toda la lista (HU-124).
    pub discard: bool,
}

/// La huella de una fuente ya usada y de dónde viene (HU-75).
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Remembered {
    /// La última con la que se vio esto mismo.
    Last(String),
    /// La del episodio anterior: se busca otro archivo de su torrent.
    Before(String),
}

impl Remembered {
    fn is(&self, source: &ReadSource) -> bool {
        match self {
            Self::Last(print) => source.fingerprint().as_ref() == Some(print),
            Self::Before(print) => source.same_pack(print),
        }
    }

    /// Lo que dice su fila.
    const fn label(&self) -> &'static str {
        match self {
            Self::Last(_) => "La última que usaste",
            Self::Before(_) => "Como el episodio anterior",
        }
    }
}

/// Las filas de la pestaña elegida y las cuentas de las pestañas.
#[derive(Default)]
pub(crate) struct Table {
    /// Primero las de la pestaña y, detrás, las que no dicen su idioma.
    pub rows: Vec<Source>,
    /// Cuántas son de la pestaña.
    pub shown: usize,
    /// Cuántas van en el primer grupo: las de la pestaña y la recordada, que puede no serlo.
    top: usize,
    /// Desde qué fila van las que se apartan al final por no responder (CA-122.4).
    quiet: usize,
    /// Todas las fuentes, se vean o no.
    pub total: usize,
    /// Idiomas que declara alguna, de más a menos fuentes.
    pub counts: Vec<(Language, usize)>,
    /// Las del idioma del perfil y de los elegidos que ninguna declara tal cual.
    own: Vec<(Language, usize)>,
}

impl Table {
    fn count(&self, language: Option<Language>) -> usize {
        match language {
            None => self.total,
            Some(language) => (self.own.iter().chain(&self.counts))
                .find(|(of, _)| *of == language)
                .map_or(0, |&(_, count)| count),
        }
    }

    /// Las que no respondieron, estén donde estén.
    pub(crate) fn failed(&self) -> Vec<RowId> {
        (self.rows.iter())
            .filter(|source| source.link.is_some_and(Link::failed))
            .map(|source| source.id)
            .collect()
    }

    /// Si, ya con todas las respuestas, ninguna fuente trae los idiomas elegidos (CA-66.4).
    pub(crate) fn none_in(&self, tab: &SourceTab, searching: bool) -> bool {
        !tab.languages().is_empty() && !searching && self.shown == 0 && self.total > 0
    }

    /// El hijo de la lista que ocupa cada fila: `lead` van antes; entre los dos primeros grupos,
    /// uno con el aviso de `notice` y el título, y otro antes de las que no respondieron.
    pub(crate) fn slots(&self, lead: usize, notice: bool) -> Vec<usize> {
        let between = usize::from(notice || self.top < self.quiet);
        (0..self.rows.len())
            .map(|i| {
                let titles = if i < self.top { 0 } else { between };
                lead + i + titles + usize::from(i >= self.quiet)
            })
            .collect()
    }
}

impl Found {
    /// Da el informe para añadir respuestas y olvida lo calculado con el anterior.
    pub(crate) fn edit(&mut self) -> &mut StreamsReport {
        self.table = None;
        self.read = None;
        &mut self.report
    }

    /// Filas que hay que mostrar para `key`, que se calculan solo si cambió algo.
    pub(crate) fn table(&mut self, key: TableKey, checks: &Checks) -> Rc<Table> {
        if let Some((of, table)) = &self.table
            && *of == key
        {
            return table.clone();
        }
        let report = &*self.read.get_or_insert_with(|| self.report.read());
        let known = |stream: &Stream| checks::known(&checks.states, stream);
        let mut rows = report.in_tab(&key.tab, &known);
        let shown = rows.shown.len();
        // En cada grupo, de la más rápida a la más lenta; las demás conservan su orden (CA-122.5).
        for group in [&mut rows.shown, &mut rows.unknown] {
            group.sort_by_key(|source| place(checks.link(&source.stream), key.discard));
        }
        let failed = |source: &ReadSource| checks.link(&source.stream).is_some_and(Link::failed);
        let last = pin_last(&mut rows, key.last.as_ref(), |source| {
            key.discard || !failed(source)
        });
        let mut quiet = Vec::new();
        for group in [&mut rows.shown, &mut rows.unknown] {
            let (out, stay) = std::mem::take(group)
                .into_iter()
                .partition(|source| key.discard && failed(source));
            *group = stay;
            let mut out: Vec<_> = out;
            quiet.append(&mut out);
        }
        let links = || (rows.shown.iter().chain(&rows.unknown)).map(|s| checks.link(&s.stream));
        let fastest = fastest(links());
        let counts = if key.languages {
            report.language_counts(&known)
        } else {
            Vec::new()
        };
        let own = (key.profile.iter().chain(key.tab.languages()))
            .filter(|&&language| !counts.iter().any(|&(of, _)| of == language))
            .map(|&language| {
                let rows = report.in_tab(&SourceTab::language(language), &known);
                (language, rows.shown.len())
            })
            .collect();
        let table = Rc::new(Table {
            shown,
            top: rows.shown.len(),
            quiet: rows.shown.len() + rows.unknown.len(),
            total: report.len(),
            counts,
            own,
            rows: rows
                .shown
                .into_iter()
                .chain(rows.unknown)
                .chain(quiet)
                .map(|source| Source {
                    link: checks.link(&source.stream),
                    fastest: fastest.is_some() && checks.link(&source.stream) == fastest,
                    last: last
                        .filter(|(id, _)| *id == source.id)
                        .map(|(_, label)| label),
                    ..Source::new(source, checks::state(&checks.states, &source.stream), &key)
                })
                .collect(),
        });
        self.table = Some((key, table.clone()));
        table
    }
}

/// Puesto de una fuente en su grupo: las que respondieron, de la más rápida a la más lenta, y las
/// demás. Sin `discard`, las que fallan van tras las probadas y antes que las otras (CA-124.3).
fn place(link: Option<Link>, discard: bool) -> (u8, Duration) {
    match link {
        Some(Link::Alive(after)) => (0, after),
        _ if discard => (1, Duration::ZERO),
        Some(link) if link.failed() => (2, Duration::ZERO),
        Some(_) => (1, Duration::ZERO),
        None => (3, Duration::ZERO),
    }
}

/// La respuesta más rápida, con dos o más y ninguna prueba pendiente (CA-122.3).
fn fastest(links: impl Iterator<Item = Option<Link>>) -> Option<Link> {
    let mut times = Vec::new();
    for link in links.flatten() {
        match link {
            Link::Alive(after) => times.push(after),
            Link::Testing { .. } => return None,
            Link::Silent => {}
        }
    }
    (times.len() > 1)
        .then(|| times.into_iter().min().map(Link::Alive))
        .flatten()
}

/// Sube al principio la fuente recordada, si está en la pestaña, y dice cuál es y su etiqueta.
/// Un torrent sin semillas, o la que no cumple `can_lead`, se queda en su sitio: ahí iría el foco
/// y no arrancaría.
fn pin_last(
    rows: &mut TabSources,
    last: Option<&Remembered>,
    can_lead: impl Fn(&ReadSource) -> bool,
) -> Option<(RowId, &'static str)> {
    let last = last?;
    let is_last = |source: &&ReadSource| last.is(source);
    // Dos archivos distintos del paquete para un episodio: no se sabe cuál es.
    let mut prints = (rows.shown.iter().chain(&rows.unknown))
        .filter(|source| is_last(source))
        .map(|source| source.fingerprint());
    let first = prints.next()?;
    if prints.any(|print| print != first) {
        return None;
    }
    let group = if rows.shown.iter().any(is_last) {
        &mut rows.shown
    } else {
        &mut rows.unknown
    };
    let at = group.iter().position(is_last)?;
    let source = group[at];
    if source.seeders != Some(0) && can_lead(source) {
        group.remove(at);
        rows.shown.insert(0, source);
    }
    Some((source.id, last.label()))
}

/// Los idiomas y sus cuentas (CA-66.1): el del perfil, «Todas» (`None`) y los demás en el orden
/// en que aparecieron. Los elegidos salen aunque este título no los traiga.
pub(crate) fn tabs(
    profile: Option<Language>,
    others: &[Language],
    chosen: &SourceTab,
    table: &Table,
) -> Vec<(Option<Language>, Option<usize>)> {
    // Un perfil en «español» a secas tiene elegidas las dos variantes, que ya van en `chosen`.
    let mut tabs: Vec<_> = (profile.filter(|&language| language != Language::Spanish))
        .map(Some)
        .into_iter()
        .chain([None])
        .collect();
    for &language in others.iter().chain(chosen.languages()) {
        if !tabs.contains(&Some(language)) {
            tabs.push(Some(language));
        }
    }
    tabs.into_iter()
        .map(|tab| (tab, (table.total > 0).then(|| table.count(tab))))
        .collect()
}

/// Una fuente con los textos de su fila ya leídos.
pub(crate) struct Source {
    /// Con qué se identifica su fila.
    pub id: RowId,
    /// El stream del addon.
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
    /// La etiqueta de la fuente recordada.
    last: Option<&'static str>,
    /// Cómo va o en qué quedó la prueba de su conexión (HU-122).
    link: Option<Link>,
    /// Es la que antes respondió.
    pub(crate) fastest: bool,
}

impl Source {
    fn new(source: &ReadSource, state: Option<&Check>, key: &TableKey) -> Self {
        let stream = &source.stream;
        let torrent = matches!(stream.source, StreamSource::Torrent(_));
        let checked = match state {
            Some(Check::Known(found)) => Some(found),
            _ => None,
        };
        let (audio, subtitles) = if key.languages {
            let found = source.languages(checked.map(|found| found.audio.clone()));
            // De los elegidos, el que mejor sirve esta fuente.
            let wanted = (key.tab.languages().iter().copied())
                .min_by_key(|language| language.distance(&found))
                .or(key.profile);
            let video = checked.and_then(|found| found.subtitles.as_deref());
            (
                labels::audio(&found, wanted, key.original),
                labels::subtitles(video, source, key.subtitles)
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
            id: source.id,
            resolution: resolution_label(source.resolution),
            size: source.size.map(video_size),
            seeders: source.seeders.filter(|_| torrent),
            version: if source.version.is_empty() {
                "Fuente sin nombre".to_owned()
            } else {
                source.version.clone()
            },
            audio,
            note,
            subtitles,
            checkable: key.languages && checkable(source, state),
            checking: state == Some(&Check::Checking),
            last: None,
            link: None,
            fastest: false,
            stream: stream.clone(),
        }
    }

    /// Si no respondió y se puede volver a probar.
    fn retryable(&self, engine_on: bool) -> bool {
        self.link.is_some_and(Link::failed)
            && (engine_on || matches!(self.stream.source, StreamSource::Url(_)))
    }

    /// Si su fila lleva un botón, de probar o de comprobar el idioma.
    pub(crate) fn has_button(&self, engine_on: bool) -> bool {
        self.retryable(engine_on) || (engine_on && self.checkable)
    }

    /// Lo que dice la fila de su conexión, y con `spoken`, lo que oye un lector de pantalla.
    fn link_note(&self, spoken: bool) -> Option<String> {
        Some(match self.link? {
            Link::Testing { .. } => "Probando…".into(),
            Link::Silent => "No respondió".into(),
            Link::Alive(after) => {
                let time = format!("{:.1} s", after.as_secs_f32()).replace('.', ",");
                if self.fastest {
                    format!("La más rápida: {time}")
                } else if spoken {
                    format!("Responde en {time}")
                } else {
                    time
                }
            }
        })
    }
}

/// Lo que hace falta para dibujar el diálogo de fuentes.
pub(crate) struct Panel<'a> {
    /// Título del diálogo.
    pub title: String,
    /// Qué se va a ver, para el lector de pantalla.
    pub subject: &'static str,
    /// En qué punto está la búsqueda.
    pub state: &'a StreamsState,
    /// Las filas de `state`; vacía mientras no hay informe.
    pub table: Rc<Table>,
    /// Los idiomas que se ofrecen; sin ellos no hay botón (CA-66.12).
    pub tabs: Vec<(Option<Language>, Option<usize>)>,
    /// Se ven los idiomas en lugar de la lista.
    pub choosing: bool,
    /// Tamaño de letra y alto de la ventana, en píxeles, para saber qué filas caben.
    pub rem: f32,
    /// Alto de la ventana, en píxeles.
    pub window_height: f32,
    /// Idiomas elegidos.
    pub tab: SourceTab,
    /// Desplazamiento de las pestañas.
    pub tabs_scroll: &'a ScrollHandle,
    /// Desplazamiento de la lista.
    pub scroll: &'a ScrollHandle,
    /// Falta algún addon por responder.
    pub searching: bool,
    /// Fila que no debe moverse al llegar más fuentes.
    pub anchor: Option<Anchor>,
    /// La lista ya se tocó: necesita sitio de sobra para mantener una fila donde estaba.
    pub touched: bool,
    /// Estado del motor de torrents.
    pub engine: Engine,
    /// Fila con el foco.
    pub focused: Option<RowId>,
    /// Fila bajo el puntero.
    pub pointed: Option<RowId>,
    /// Se está abriendo una fuente.
    pub waiting: bool,
    /// Fallo de la última fuente elegida.
    pub error: Option<&'a str>,
}

impl Panel<'_> {
    /// Dibuja el diálogo, o el menú de idiomas si está abierto.
    pub fn render(self, cx: &mut Context<MovieView>) -> gpui::AnyElement {
        if self.choosing {
            let menu = self.language_menu(cx);
            return SidePanel {
                dialog: DIALOG,
                subject: self.title,
                title: "Idiomas de las fuentes",
                close_key: "sources/close",
                note: self.searching.then_some("Buscando más fuentes…"),
            }
            .render(vec![menu], |view, cx| view.dismiss_sources(cx), cx);
        }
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
            // Con la conexión lenta, es durante esta espera cuando hace falta decirlo.
            StreamsState::Ready(found) if !rows && self.searching => div()
                .flex_1()
                .children(connection_line(&found.report, true).map(|line| secondary().child(line)))
                .child(loading())
                .into_any_element(),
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

    /// El botón que abre los idiomas, en una fila de alto fijo.
    fn tab_row(&self, cx: &mut Context<MovieView>) -> Div {
        let chosen = match self.tab.languages() {
            [] => "Todas".to_owned(),
            [one] => language_name(*one).to_owned(),
            [one, two] => format!("{}, {}", language_name(*one), language_name(*two)),
            more => format!("{} idiomas", more.len()),
        };
        let label = if self.table.total > 0 {
            format!("{chosen} · {}", self.table.shown)
        } else {
            chosen
        };
        let mut spot = Spot::new(OPEN_TABS).in_dialog(DIALOG);
        if let Some(first) = self.table.rows.first() {
            spot = spot.toward(Dir::Down, row_key(first.id));
        }
        let name = format!("Idiomas de las fuentes: {label}");
        div()
            .debug_selector(|| "sources-tabs".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .h(rems(2.75))
            .child(input::clickable(
                icon_text_button(
                    OPEN_TABS,
                    icon::SLIDERS,
                    label,
                    theme::surface_2(),
                    theme::text(),
                )
                .role(gpui::accesskit::Role::Button)
                .aria_label(name),
                spot,
                cx,
                |view, _, _, cx| view.choose_languages(cx),
            ))
    }

    /// La lista de idiomas, en lugar de la de fuentes: se marcan uno o varios (CA-66.1).
    fn language_menu(&self, cx: &mut Context<MovieView>) -> AnyElement {
        let options = self.tabs.iter().enumerate().map(|(i, &(language, count))| {
            let key = tab_key(language);
            let name = language.map_or("Todas", language_name);
            let label = count.map_or_else(|| name.to_owned(), |count| format!("{name} · {count}"));
            let on = match language {
                Some(language) => self.tab.languages().contains(&language),
                None => self.tab.languages().is_empty(),
            };
            let selector = key.clone();
            input::clickable(
                marked(SharedString::from(key.clone()), label, on, true)
                    .flex_shrink_0()
                    .debug_selector(move || selector.clone()),
                Spot::new(key)
                    .in_dialog(DIALOG)
                    .in_list(self.tabs_scroll, i),
                cx,
                move |view, _, _, cx| view.choose_tab(language, cx),
            )
        });
        let options: Vec<_> = options.collect();
        div()
            .debug_selector(|| "sources-languages".into())
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(secondary().child("Marca uno o varios. Tu perfil lo recuerda."))
            .child(
                div()
                    .id("sources-languages")
                    .track_scroll(self.tabs_scroll)
                    .w_full()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(options),
            )
            .child(input::clickable(
                confirm_button("sources-languages-done", "Listo")
                    .flex_none()
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Listo"),
                Spot::new("sources/languages-done").in_dialog(DIALOG),
                cx,
                |view, _, _, cx| view.dismiss_sources(cx),
            ))
            .into_any_element()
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
                    confirm_button("sources-addons", "Ir a Fuentes")
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Ir a Fuentes"),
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
        let notice = self.table.none_in(&self.tab, self.searching);
        let painted = self.painted_rows();
        let slots = self.table.slots(lead(report, self.searching), notice);
        let mut shown: Vec<_> = (self.table.rows.iter().zip(slots).enumerate())
            .map(|(i, (source, slot))| {
                // Lejos de la vista, un hueco igual de alto: una lista larga cuesta lo mismo que
                // una corta y cada fila sigue siendo el hijo `slot`. La primera y la enfocada se
                // pintan siempre, porque el foco puede ir a ellas.
                if i == 0 || painted.contains(&i) || self.focused == Some(source.id) {
                    self.source_row(i == 0, slot, source, &anchored, cx)
                } else {
                    div().h(rems(ROW)).flex_shrink_0().into_any_element()
                }
            })
            .collect();
        let quiet = shown.split_off(self.table.quiet);
        let unknown = shown.split_off(self.table.top);
        let (scroll, rem, len) = (self.scroll.clone(), self.rem, self.table.rows.len());
        // Al pintar, el foco pudo llevar la lista a otra parte: otro fotograma con esas filas.
        let watch = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let height = f32::from(scroll.bounds().size.height);
                let seen = in_view(-f32::from(scroll.offset().y), height, rem);
                if seen.start < painted.start.min(len) || seen.end.min(len) > painted.end {
                    window.request_animation_frame();
                }
            },
        );
        let list = div()
            .id("sources-list")
            .debug_selector(|| "sources-list".into())
            .track_scroll(self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(rems(ROW_GAP))
            .children(connection_line(report, self.searching).map(|line| secondary().child(line)))
            .children(shown)
            .children(
                (notice || !unknown.is_empty())
                    .then(|| between(notice.then_some(&self.tab), !unknown.is_empty())),
            )
            .children(unknown)
            .children((!quiet.is_empty()).then(|| {
                secondary()
                    .debug_selector(|| "sources-quiet".into())
                    .flex_shrink_0()
                    .py_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child("No respondieron")
            }))
            .children(quiet)
            .when(self.table.total == 0, |list| {
                list.child(self.nothing(report, cx))
            })
            .children(room.map(|height| div().h(height).flex_shrink_0()))
            .child(watch.absolute().size_0());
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

    /// Las filas que se pintan enteras.
    fn painted_rows(&self) -> std::ops::Range<usize> {
        let bounds = self.scroll.bounds().size;
        // Antes del primer fotograma no hay medidas: caben menos que en toda la ventana.
        let height = if bounds.height > px(0.) {
            f32::from(bounds.height)
        } else {
            self.window_height
        };
        let anchored = self.anchor.and_then(|anchor| {
            let at = (self.table.rows.iter()).position(|source| source.id == anchor.row)?;
            Some(at as f32 * (ROW + ROW_GAP) * self.rem - f32::from(anchor.y))
        });
        let top = anchored.unwrap_or_else(|| -f32::from(self.scroll.offset().y));
        let seen = in_view(top, height, self.rem);
        seen.start.saturating_sub(OVERDRAW)..seen.end + OVERDRAW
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
        // Arriba desde la primera fila se vuelve al botón de los idiomas.
        let up = first && !self.tabs.is_empty();
        let spot = |key: String| {
            let spot = Spot::new(key).in_dialog(DIALOG).in_list(self.scroll, slot);
            if up {
                spot.toward(Dir::Up, OPEN_TABS)
            } else {
                spot
            }
        };
        let retry = source.retryable(self.engine == Engine::On);
        let check = self.check_button(source).map(|button| {
            let source = source.stream.source.clone();
            input::clickable(
                button,
                spot(check_key(id)),
                cx,
                move |view, event, _, cx| {
                    // Pulsarlo no reproduce.
                    cx.stop_propagation();
                    let now = cx.background_executor().now();
                    if view.listing.stale_click(event, id, now) {
                        return;
                    }
                    match &source {
                        source if retry => view.test(source.clone(), cx),
                        StreamSource::Torrent(file) => view.check(file.clone(), cx),
                        StreamSource::Url(_) => {}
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
        let engine_on = self.engine == Engine::On;
        source.has_button(engine_on).then(|| {
            let key = check_key(source.id);
            let (data, name, busy) = if source.retryable(engine_on) {
                let testing = matches!(source.link, Some(Link::Testing { .. }));
                (icon::ROTATE_CW, "Probar de nuevo", testing)
            } else {
                (icon::VOLUME_SEARCH, "Comprobar idioma", source.checking)
            };
            let tint = if busy {
                theme::border()
            } else {
                theme::text_secondary()
            };
            icon_button(
                SharedString::from(key.clone()),
                data,
                name,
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

/// Entre los dos grupos, sin foco: que ninguna es de los idiomas elegidos y el título de las que
/// no dicen el suyo (CA-66.4).
fn between(none_in: Option<&SourceTab>, unknown: bool) -> Div {
    let notice = none_in.map(|tab| {
        let names: Vec<_> = (tab.languages().iter())
            .map(|&language| labels::spoken(language))
            .collect();
        div()
            .debug_selector(|| "sources-no-language".into())
            .child(format!("Ninguna en {} por ahora.", names.join(" o ")))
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
pub(crate) fn lead(report: &StreamsReport, searching: bool) -> usize {
    usize::from(connection_line(report, searching).is_some())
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
        .children(source.link_note(false).map(|note| {
            let data = if matches!(source.link, Some(Link::Alive(_))) {
                icon::CHECK
            } else {
                icon::GAUGE
            };
            fact(data, note).debug_selector(move || format!("source-link-{addon}-{n}"))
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
        .h(rems(ROW))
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
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(source.version.clone()),
                        )
                        .children(source.last.map(|label| {
                            secondary()
                                .debug_selector(move || format!("source-last-{addon}-{n}"))
                                .flex_none()
                                .child(label)
                        })),
                )
                .child(facts),
        )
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
        source.last.map(str::to_lowercase),
        source.resolution.clone(),
        source.size.clone(),
        source.seeders.map(seeds_text),
        source.link_note(true).map(|note| note.to_lowercase()),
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

/// Solo mientras se busca: al terminar ya no queda nada que esperar.
fn connection_line(report: &StreamsReport, searching: bool) -> Option<String> {
    (searching && report.connection == Connection::Slow).then(|| {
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
    fn the_slow_connection_line_goes_away_when_the_search_ends() {
        let report = StreamsReport {
            addons: vec![],
            installed: 1,
            connection: Connection::Slow,
            mbps: None,
        };
        assert!(connection_line(&report, true).is_some());
        assert_eq!(connection_line(&report, false), None);
        assert_eq!((lead(&report, true), lead(&report, false)), (1, 0));
    }

    #[test]
    fn the_accessible_name_says_resolution_size_seeds_and_addon() {
        let mut stream = Stream {
            addon: "Prueba".into(),
            name: "Prueba\n4k".into(),
            description: "Versión.larga.mkv\n👤 45 💾 2.1 GB".into(),
            size_bytes: None,
            binge_group: None,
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
            last: None,
            discard: true,
        };
        let name = |stream: &Stream, state: Option<&Check>, engine_on| {
            accessible_name(
                &Source::new(&ReadSource::new((0, 0), stream), state, &key),
                engine_on,
            )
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
            (SourceTab::language(Language::English), "EN"),
            (SourceTab::All, "Doblada ES-MX"),
        ] {
            let key = TableKey {
                tab,
                profile: Some(Language::SpanishLatam),
                ..key.clone()
            };
            let audio = Source::new(&ReadSource::new((0, 0), &stream), None, &key)
                .audio
                .unwrap();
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
