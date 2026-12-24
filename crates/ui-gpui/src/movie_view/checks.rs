//! Comprobación del idioma de las fuentes por torrent de la lista abierta (HU-65, AD-106).

use super::MovieView;
use crate::player::view::PlayerView;
use crate::screens::library::Languages;
use crate::screens::sources::{self, StreamsState};
use crate::torrent_panel::{Engine, category};
use application::{
    SourceLanguages, TorrentError, Torrents, Track, TrackInfo, Tracks, source_codes,
};
use domain::{Language, Stream, StreamSource, TorrentFile};
use futures::channel::oneshot;
use gpui::{App, ClickEvent, Context, Entity, Task};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// Comprobaciones a la vez; las demás esperan turno aquí, porque en el motor la espera les
/// gastaría el plazo.
const AT_ONCE: usize = 5;
/// Cuántas se comprueban solas al abrir las fuentes (CA-65.1).
const AUTOMATIC: usize = 5;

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

/// Una comprobación en su propio hilo. Al soltarla se cancela y su resultado no llega.
struct Job {
    cancelled: Arc<AtomicBool>,
    _task: Task<()>,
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
}

impl Checks {
    fn cancel(&mut self) {
        self.queue.clear();
        self.running.clear();
        self.states.retain(|_, check| *check != Check::Checking);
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

    /// Las de más semillas que no dicen su idioma, con todas las respuestas ya recibidas
    /// (CA-65.1, CA-66.5). Sin motor, con lo del idioma apagado o sin la automática, ninguna.
    pub(super) fn auto_check(&mut self, cx: &mut Context<Self>) {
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
        let states = &self.checks.states;
        let chosen = self.checks.automatic.get_or_insert_with(|| {
            let mut chosen: Vec<TorrentFile> = Vec::new();
            // En el orden de CA-17.10, no en el del idioma.
            for stream in found.report.streams() {
                if let StreamSource::Torrent(file) = &stream.source
                    && stream.seeders() != Some(0)
                    && sources::unsaid(stream)
                    && !states.contains_key(&key_of(file))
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
        let Some(torrents) = self.torrents_on(cx) else {
            return;
        };
        while self.checks.running.len() < AT_ONCE {
            let Some(file) = self.checks.queue.pop_front() else {
                break;
            };
            let key = key_of(&file);
            let cancelled = Arc::new(AtomicBool::new(false));
            let (send, receive) = oneshot::channel();
            let (torrents, flag) = (torrents.clone(), cancelled.clone());
            // Hilo propio: puede bloquear 15 s y no debe quitar sitio a imágenes y fichas.
            // Si no se puede crear, `send` se suelta y la fila dice que no se pudo.
            let spawned = std::thread::Builder::new()
                .name("language-check".into())
                .spawn(move || {
                    send.send(torrents.check_languages(&file, &flag)).ok();
                });
            if let Err(error) = spawned {
                tracing::warn!(%error, "no se pudo comprobar una fuente");
            }
            let done = key.clone();
            let task = cx.spawn(async move |this, cx| {
                let result = receive
                    .await
                    .unwrap_or_else(|_| Err(TorrentError::Open("sin resultado".into())));
                this.update(cx, |view, cx| view.checked(done, result, cx))
                    .ok();
            });
            self.checks.running.insert(
                key,
                Job {
                    cancelled,
                    _task: task,
                },
            );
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

    /// Recuerda también los idiomas de lo que se reproduce, a partir de sus pistas (CA-65.6,
    /// CA-62.1). Los subtítulos externos no son del video.
    pub(super) fn remember_tracks(
        &mut self,
        stream: &Stream,
        playback: &Entity<PlayerView>,
        cx: &App,
    ) {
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
