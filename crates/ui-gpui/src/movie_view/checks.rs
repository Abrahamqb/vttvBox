//! Comprobación del idioma de las fuentes por torrent de la lista abierta (HU-65, AD-106) y prueba
//! de la conexión de las primeras (HU-119, AD-155).

use super::MovieView;
use crate::player::view::PlayerView;
use crate::screens::library::{Languages, TestSources};
use crate::screens::sources::{self, StreamsState};
use crate::torrent_panel::{Engine, category};
use application::{
    SourceLanguages, SourceTab, TorrentError, Torrents, Track, TrackInfo, Tracks, source_codes,
};
use domain::{Language, Stream, StreamSource, TorrentFile};
use futures::channel::oneshot;
use gpui::{App, ClickEvent, Context, Entity, Task};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Comprobaciones y pruebas a la vez; las demás esperan turno aquí, porque en el motor la espera les
/// gastaría el plazo.
const AT_ONCE: usize = 5;
/// Cuántas se comprueban solas al abrir las fuentes (CA-65.1).
const AUTOMATIC: usize = 5;
/// Cuántas fuentes de la lista se prueban solas (CA-119.2).
const TESTED: usize = 10;

/// Un archivo de un torrent: lo que se comprueba y se recuerda.
pub(crate) type FileKey = (String, Option<u32>);

/// Comprobación del idioma de una fuente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Check {
    /// En curso.
    Checking,
    /// Terminada, con los idiomas encontrados.
    Known(SourceLanguages),
    /// No se pudo leer el archivo.
    Failed,
}

/// Con qué se reconoce una fuente probada: varios addons pueden dar la misma.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum LinkKey {
    /// Un archivo de un torrent.
    File(FileKey),
    /// Una dirección directa.
    Url(String),
}

impl From<&StreamSource> for LinkKey {
    fn from(source: &StreamSource) -> Self {
        match source {
            StreamSource::Torrent(file) => Self::File(key_of(file)),
            StreamSource::Url(url) => Self::Url(url.clone()),
        }
    }
}

/// Prueba de la conexión de una fuente (HU-119).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Link {
    /// En curso o esperando turno. Con `again` ya había fallado, y no se mueve hasta que responda.
    Testing {
        /// Es un reintento.
        again: bool,
    },
    /// Entregó sus primeros datos en este tiempo.
    Alive(Duration),
    /// No entregó nada.
    Silent,
}

impl Link {
    /// Si va en el grupo de las que no respondieron.
    pub(crate) const fn failed(self) -> bool {
        matches!(self, Self::Silent | Self::Testing { again: true })
    }

    /// En qué queda si se cancela su prueba.
    const fn cancelled(self) -> Option<Self> {
        match self {
            Self::Testing { again: false } => None,
            Self::Testing { again: true } => Some(Self::Silent),
            done => Some(done),
        }
    }
}

/// En qué quedó la prueba de una fuente.
enum Tested {
    /// Respondió: cuánto tardó y, si se pidieron y se leyeron, sus idiomas.
    Alive(Duration, Option<SourceLanguages>),
    Silent,
    /// No se pudo probar por algo que no es de la fuente.
    Untested,
}

/// Una comprobación en su propio hilo. Al soltarla se cancela y su resultado no llega.
struct Job {
    cancelled: Arc<AtomicBool>,
    _task: Task<()>,
}

impl Job {
    /// Hace `work` en un hilo y entrega su resultado a `done`, o `None` si el hilo no se pudo crear.
    fn start<T: Send + 'static>(
        work: impl FnOnce(&AtomicBool) -> T + Send + 'static,
        done: impl FnOnce(&mut MovieView, Option<T>, &mut Context<MovieView>) + 'static,
        cx: &mut Context<MovieView>,
    ) -> Self {
        let cancelled = Arc::new(AtomicBool::new(false));
        let (send, receive) = oneshot::channel();
        let flag = cancelled.clone();
        // Hilo propio: puede bloquear 15 s y no debe quitar sitio a imágenes y fichas.
        // Si no se puede crear, `send` se suelta.
        let spawned = std::thread::Builder::new()
            .name("source-check".into())
            .spawn(move || {
                send.send(work(&flag)).ok();
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "no se pudo comprobar una fuente");
        }
        let task = cx.spawn(async move |this, cx| {
            let result = receive.await.ok();
            this.update(cx, |view, cx| done(view, result, cx)).ok();
        });
        Self {
            cancelled,
            _task: task,
        }
    }
}

/// Prueba un torrent. Lo que falla en este equipo no cuenta contra la fuente.
fn test_torrent(
    torrents: &Torrents,
    file: &TorrentFile,
    languages: bool,
    flag: &AtomicBool,
) -> Tested {
    match torrents.answers(file, languages, flag) {
        Ok((after, found)) => Tested::Alive(after, found),
        Err(TorrentError::Off | TorrentError::Start(_) | TorrentError::NoSpace) => Tested::Untested,
        Err(error) => {
            // El texto del motor puede traer nombres o direcciones: solo la categoría.
            tracing::warn!(category = category(&error), "una fuente no respondió");
            Tested::Silent
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

/// Comprobaciones de las fuentes de la ficha.
#[derive(Default)]
pub(crate) struct Checks {
    /// Estado de cada archivo.
    pub(crate) states: HashMap<FileKey, Check>,
    queue: VecDeque<TorrentFile>,
    running: HashMap<FileKey, Job>,
    /// Las que se comprueban solas, elegidas una vez por apertura del panel.
    automatic: Option<Vec<TorrentFile>>,
    /// Cuándo llegó el resultado que quitó el botón de una fila.
    settled: HashMap<FileKey, Instant>,
    /// Pruebas de conexión.
    pub(crate) links: HashMap<LinkKey, Link>,
    link_queue: VecDeque<StreamSource>,
    link_running: HashMap<LinkKey, Job>,
    /// Las que se prueban solas y los idiomas con que se eligieron.
    first: Option<(SourceTab, Vec<StreamSource>)>,
}

impl Checks {
    fn cancel(&mut self) {
        self.cancel_torrents();
        self.cancel_links(|_| true);
    }

    /// Lo que depende del motor de torrents.
    fn cancel_torrents(&mut self) {
        self.queue.clear();
        self.running.clear();
        self.states.retain(|_, check| *check != Check::Checking);
        self.cancel_links(|key| matches!(key, LinkKey::File(_)));
    }

    fn cancel_links(&mut self, which: impl Fn(&LinkKey) -> bool) {
        self.link_queue.retain(|source| !which(&source.into()));
        self.link_running.retain(|key, _| !which(key));
        self.links.retain(|key, link| {
            if which(key) {
                let Some(left) = link.cancelled() else {
                    return false;
                };
                *link = left;
            }
            true
        });
    }

    fn busy(&self) -> usize {
        self.running.len() + self.link_running.len()
    }

    /// Entregó datos por otra vía: ya no cuenta como que no responde.
    fn answered(&mut self, key: &LinkKey) {
        if self.links.get(key) == Some(&Link::Silent) {
            self.links.remove(key);
        }
    }

    /// Prueba de la conexión de una fuente, si se hizo o está en curso.
    pub(crate) fn link(&self, stream: &Stream) -> Option<Link> {
        self.links.get(&(&stream.source).into()).copied()
    }

    /// Un clic de ratón sobre una fila que acaba de perder su botón pudo apuntarse a él.
    pub(crate) fn just_settled(&self, stream: &Stream, event: &ClickEvent, now: Instant) -> bool {
        matches!(event, ClickEvent::Mouse(_))
            && file_key(stream)
                .and_then(|key| self.settled.get(&key))
                .is_some_and(|&at| now.duration_since(at) < sources::CLICK_GRACE)
    }
}

fn key_of(file: &TorrentFile) -> FileKey {
    (file.info_hash.clone(), file.file_index)
}

/// Clave del archivo de una fuente de torrent; `None` si es directa.
pub(crate) fn file_key(stream: &Stream) -> Option<FileKey> {
    match &stream.source {
        StreamSource::Torrent(file) => Some(key_of(file)),
        StreamSource::Url(_) => None,
    }
}

/// Comprobación de una fuente, si se hizo o está en curso.
pub(crate) fn state<'a>(states: &'a HashMap<FileKey, Check>, stream: &Stream) -> Option<&'a Check> {
    states.get(&file_key(stream)?)
}

/// Los idiomas de audio ya comprobados de `stream`.
pub(crate) fn known(states: &HashMap<FileKey, Check>, stream: &Stream) -> Option<Vec<Language>> {
    match state(states, stream)? {
        Check::Known(found) => Some(found.audio.clone()),
        Check::Checking | Check::Failed => None,
    }
}

impl MovieView {
    fn torrents_on(&self, cx: &App) -> Option<Torrents> {
        let panel = self.torrents.read(cx);
        (*panel.engine() == Engine::On)
            .then(|| panel.torrents())
            .flatten()
    }

    /// Trae lo ya comprobado de `streams` antes de pintarlos, para que no cambien después.
    pub(super) fn recall(&mut self, streams: &[Stream], cx: &App) {
        let Some(torrents) = self.torrents.read(cx).torrents() else {
            return;
        };
        let files: Vec<_> = streams
            .iter()
            .filter_map(|stream| match &stream.source {
                StreamSource::Torrent(file) => Some(file.clone()),
                StreamSource::Url(_) => None,
            })
            .collect();
        if files.is_empty() {
            return;
        }
        self.streams.forget();
        match torrents.known_languages(&files) {
            Ok(known) => {
                for (file, found) in files.iter().zip(known) {
                    if let Some(found) = found {
                        self.checks
                            .states
                            .entry(key_of(file))
                            .or_insert(Check::Known(found));
                    }
                }
            }
            Err(error) => tracing::warn!(%error, "no se pudo leer lo ya comprobado"),
        }
    }

    /// Prueba las primeras de la lista, tal como la dejan los filtros, con todas las respuestas ya
    /// recibidas (CA-119.2). Las de torrent, solo con el motor encendido.
    pub(super) fn auto_test(&mut self, cx: &mut Context<Self>) {
        if !TestSources::on(cx)
            || !self.sources_open
            || self.choosing
            || !self.unanswered.is_empty()
        {
            return;
        }
        let key = self.table_key(cx);
        let tab = key.tab.clone();
        if !matches!(self.streams, StreamsState::Ready(_)) {
            return;
        }
        if self.checks.first.as_ref().is_none_or(|(of, _)| *of != tab) {
            // Las que esperaban turno eran de la lista anterior.
            let running: Vec<_> = self.checks.link_running.keys().cloned().collect();
            self.checks.cancel_links(|key| !running.contains(key));
            self.streams.forget();
            let StreamsState::Ready(found) = &mut self.streams else {
                return;
            };
            let table = found.table(key, &self.checks);
            let first = (table.rows.iter().take(TESTED))
                .map(|source| source.stream.source.clone())
                .collect();
            self.checks.first = Some((tab, first));
        }
        let first = self.checks.first.iter().flat_map(|(_, first)| first);
        for source in first.cloned().collect::<Vec<_>>() {
            if !self.checks.links.contains_key(&(&source).into()) {
                self.test(source, cx);
            }
        }
    }

    /// Prueba la conexión de una fuente. No hace nada si ya se está probando o si es un torrent
    /// con el motor apagado.
    pub(crate) fn test(&mut self, source: StreamSource, cx: &mut Context<Self>) {
        let possible = match &source {
            StreamSource::Torrent(_) => self.torrents_on(cx).is_some(),
            StreamSource::Url(_) => self.service.is_ok(),
        };
        let key = LinkKey::from(&source);
        let before = self.checks.links.get(&key);
        if !possible || matches!(before, Some(Link::Testing { .. })) {
            return;
        }
        let again = before == Some(&Link::Silent);
        self.checks.links.insert(key, Link::Testing { again });
        self.streams.forget();
        self.checks.link_queue.push_back(source);
        self.pump(cx);
        cx.notify();
    }

    /// Lanza las pruebas que caben. Van antes que los idiomas, porque ya los averiguan.
    fn pump_links(&mut self, cx: &mut Context<Self>) {
        while self.checks.busy() < AT_ONCE {
            let Some(source) = self.checks.link_queue.pop_front() else {
                break;
            };
            let key = LinkKey::from(&source);
            // Si ya se sabe su idioma, no hace falta leer las pistas.
            let languages = match &key {
                LinkKey::File(file) => {
                    Languages::on(cx)
                        && !matches!(self.checks.states.get(file), Some(Check::Known(_)))
                }
                LinkKey::Url(_) => false,
            };
            let (torrents, service) = (self.torrents_on(cx), self.service.clone().ok());
            let work = move |flag: &AtomicBool| match (&source, torrents, service) {
                (StreamSource::Torrent(file), Some(torrents), _) => {
                    test_torrent(&torrents, file, languages, flag)
                }
                (StreamSource::Url(url), _, Some(service)) => match service.answers(url) {
                    Ok(after) => Tested::Alive(after, None),
                    Err(error) => {
                        tracing::warn!(%error, "una fuente directa no respondió");
                        Tested::Silent
                    }
                },
                _ => Tested::Untested,
            };
            let done = key.clone();
            let job = Job::start(
                work,
                move |view, result, cx| {
                    view.tested(done, result.unwrap_or(Tested::Untested), languages, cx);
                },
                cx,
            );
            self.checks.link_running.insert(key, job);
        }
    }

    fn tested(&mut self, key: LinkKey, result: Tested, languages: bool, cx: &mut Context<Self>) {
        self.checks.link_running.remove(&key);
        let before = self.checks.links.remove(&key);
        let link = match result {
            Tested::Alive(after, found) => {
                if let (true, LinkKey::File(file)) = (languages, &key) {
                    let now = cx.background_executor().now();
                    self.checks.settled.insert(file.clone(), now);
                    let check = found.map_or(Check::Failed, Check::Known);
                    self.checks.states.insert(file.clone(), check);
                }
                Some(Link::Alive(after))
            }
            Tested::Silent => Some(Link::Silent),
            Tested::Untested => before.and_then(Link::cancelled),
        };
        self.checks.links.extend(link.map(|link| (key, link)));
        self.streams.forget();
        self.pump(cx);
        cx.notify();
    }

    /// Las de más semillas que no dicen su idioma, con todas las respuestas ya recibidas
    /// (CA-65.1, CA-66.5). Sin motor, con lo del idioma apagado o sin la automática, ninguna.
    pub(super) fn auto_check(&mut self, cx: &mut Context<Self>) {
        self.auto_test(cx);
        let StreamsState::Ready(found) = &self.streams else {
            return;
        };
        if !self.sources_open || !self.unanswered.is_empty() || !Languages::on(cx) {
            return;
        }
        if !self
            .torrents_on(cx)
            .is_some_and(|torrents| torrents.auto_check())
        {
            return;
        }
        let (states, links) = (&self.checks.states, &self.checks.links);
        let chosen = self.checks.automatic.get_or_insert_with(|| {
            let mut chosen: Vec<TorrentFile> = Vec::new();
            // En el orden de CA-17.10, no en el del idioma.
            for stream in found.report.streams() {
                if let StreamSource::Torrent(file) = &stream.source
                    && stream.seeders() != Some(0)
                    && sources::unsaid(stream)
                    && !states.contains_key(&key_of(file))
                    // Su prueba de conexión ya lo averigua (CA-119.6).
                    && !links.contains_key(&(&stream.source).into())
                    && !chosen.iter().any(|other| key_of(other) == key_of(file))
                    && chosen.len() < AUTOMATIC
                {
                    chosen.push(file.clone());
                }
            }
            chosen
        });
        // Al volver del reproductor, solo las que se cancelaron.
        for file in chosen.clone() {
            if !self.checks.states.contains_key(&key_of(&file)) {
                self.check(file, cx);
            }
        }
    }

    /// Comprueba el idioma de un archivo. No hace nada con el motor apagado o si ya se está
    /// comprobando.
    pub(crate) fn check(&mut self, file: TorrentFile, cx: &mut Context<Self>) {
        if self.torrents_on(cx).is_none() {
            return;
        }
        let key = key_of(&file);
        if self.checks.states.get(&key) == Some(&Check::Checking) {
            return;
        }
        self.checks.states.insert(key, Check::Checking);
        self.streams.forget();
        self.checks.queue.push_back(file);
        self.pump(cx);
        cx.notify();
    }

    fn pump(&mut self, cx: &mut Context<Self>) {
        self.pump_links(cx);
        let Some(torrents) = self.torrents_on(cx) else {
            return;
        };
        while self.checks.busy() < AT_ONCE {
            let Some(file) = self.checks.queue.pop_front() else {
                break;
            };
            let key = key_of(&file);
            let (torrents, done) = (torrents.clone(), key.clone());
            let job = Job::start(
                move |flag| torrents.check_languages(&file, flag),
                move |view, result, cx| {
                    let lost = || Err(TorrentError::Open("sin resultado".into()));
                    view.checked(done, result.unwrap_or_else(lost), cx);
                },
                cx,
            );
            self.checks.running.insert(key, job);
        }
    }

    fn checked(
        &mut self,
        key: FileKey,
        result: Result<SourceLanguages, TorrentError>,
        cx: &mut Context<Self>,
    ) {
        self.checks.running.remove(&key);
        self.streams.forget();
        match result {
            Ok(found) => {
                let now = cx.background_executor().now();
                self.checks.settled.insert(key.clone(), now);
                self.checks.answered(&LinkKey::File(key.clone()));
                self.checks.states.insert(key, Check::Known(found));
            }
            // Apagar el motor no es un fallo de la fuente.
            Err(TorrentError::Off) => {
                self.checks.states.remove(&key);
            }
            Err(error) => {
                // El texto del motor puede traer nombres o direcciones: solo la categoría.
                tracing::warn!(
                    category = category(&error),
                    "no se pudo comprobar una fuente"
                );
                self.checks.states.insert(key, Check::Failed);
            }
        }
        self.pump(cx);
        cx.notify();
    }

    pub(super) fn cancel_checks(&mut self) {
        self.checks.cancel();
        self.streams.forget();
    }

    /// Sin el motor siguen las pruebas de los enlaces directos (CA-119.7).
    pub(super) fn cancel_torrent_checks(&mut self, cx: &mut Context<Self>) {
        self.checks.cancel_torrents();
        self.streams.forget();
        self.pump(cx);
    }

    /// Recuerda también los idiomas de lo que se reproduce, a partir de sus pistas (CA-65.6,
    /// CA-62.1). Los subtítulos externos no son del video.
    pub(super) fn remember_tracks(
        &mut self,
        stream: &Stream,
        playback: &Entity<PlayerView>,
        cx: &App,
    ) {
        // Se está viendo: responde.
        self.checks.answered(&(&stream.source).into());
        self.streams.forget();
        let StreamSource::Torrent(file) = &stream.source else {
            return;
        };
        if !Languages::on(cx) {
            return;
        }
        let Some(torrents) = self.torrents.read(cx).torrents() else {
            return;
        };
        let of_video = |tracks: &[Track]| {
            tracks
                .iter()
                .filter(|track| !track.external)
                .map(|track| TrackInfo {
                    lang: track.lang.clone(),
                    title: track.title.clone(),
                    forced: track.forced,
                    hearing_impaired: track.hearing_impaired,
                    commentary: false,
                })
                .collect()
        };
        let info = &playback.read(cx).info;
        let tracks = Tracks {
            audio: of_video(&info.audio_tracks),
            subtitles: of_video(&info.subtitle_tracks),
        };
        if let Err(error) = torrents.remember_languages(file, &tracks) {
            tracing::warn!(%error, "no se pudo recordar el idioma de una fuente");
        }
        self.checks.states.insert(
            key_of(file),
            Check::Known(SourceLanguages::from(&source_codes(&tracks))),
        );
        self.streams.forget();
    }
}
