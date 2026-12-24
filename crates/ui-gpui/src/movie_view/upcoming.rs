//! Prepara el siguiente episodio antes de que haga falta (HU-81, AD-130): busca con qué seguir
//! y, si sigue en el mismo torrent, deja su archivo abierto. No toca la búsqueda de la lista.

use super::{MovieView, Watch};
use crate::torrent_panel::{Engine, category};
use application::{ListStreams, MediaSource, StreamsQuery, StreamsReport, TorrentError, Torrents};
use domain::{Episode, Stream, StreamSource, Title, TorrentFile};
use futures::{StreamExt, stream::FuturesUnordered};
use gpui::{AsyncApp, BackgroundExecutor, Context, Task};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Cuánto vale una dirección directa ya encontrada (CA-81.1).
const URL_LIFE: Duration = Duration::from_secs(600);

/// Lo preparado para el episodio que sigue al que se ve. Soltarlo cancela la búsqueda y suelta
/// lo abierto.
pub(super) struct Upcoming {
    episode: Episode,
    found: Option<Found>,
    pub(super) ahead: Option<Ahead>,
    _search: Task<()>,
}

/// La búsqueda que ya dio con qué seguir.
pub(super) struct Found {
    pub(super) query: Arc<StreamsQuery>,
    pub(super) report: StreamsReport,
    pub(super) unanswered: Vec<usize>,
    stream: Stream,
    at: Instant,
}

impl Found {
    /// La dirección directa ya no vale.
    fn stale(&self, now: Instant) -> bool {
        matches!(self.stream.source, StreamSource::Url(_))
            && now.saturating_duration_since(self.at) > URL_LIFE
    }
}

/// El archivo que se está dejando abierto, o ya abierto.
pub(super) struct Ahead {
    pub(super) file: TorrentFile,
    pub(super) stop: Stop,
    source: Task<Result<Held, TorrentError>>,
}

/// Al soltarlo, la apertura deja de adelantar y entrega lo que tenga.
pub(super) struct Stop(pub(super) Arc<AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Soltar una fuente de torrent bloquea: se suelte donde se suelte, va fuera del hilo de la
/// interfaz.
struct Held(Option<Box<dyn MediaSource>>, BackgroundExecutor);

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(source) = self.0.take() {
            self.1.spawn(async move { drop(source) }).detach();
        }
    }
}

impl Ahead {
    /// La fuente abierta, sin adelantar más; `None` si no se pudo abrir.
    pub(super) async fn take(self) -> Option<Box<dyn MediaSource>> {
        let Self { stop, source, .. } = self;
        drop(stop);
        source.await.ok()?.0.take()
    }
}

impl Upcoming {
    /// Con qué se sigue en `episode`, si ya se sabe y aún vale. Es lo que consulta el salto, a
    /// mano o solo (HU-80).
    pub(super) fn ready(&self, episode: &Episode, now: Instant) -> Option<&Stream> {
        let found = self.found.as_ref().filter(|_| self.episode == *episode)?;
        (!found.stale(now)).then_some(&found.stream)
    }

    pub(super) fn into_parts(self) -> Option<(Found, Option<Ahead>)> {
        Some((self.found?, self.ahead))
    }
}

impl MovieView {
    /// Lo que dice el reproductor mientras se ve algo: si ya faltan los últimos minutos y si está
    /// sin datos. El episodio que se ve va primero (CA-81.3).
    pub(super) fn prepare_next(&mut self, ending: bool, starved: bool, cx: &mut Context<Self>) {
        if starved {
            if let Some(ahead) = self.upcoming.as_ref().and_then(|u| u.ahead.as_ref()) {
                ahead.stop.0.store(true, Ordering::SeqCst);
            }
            return;
        }
        let Some(next) = self.around.1.clone().filter(|_| ending) else {
            return;
        };
        self.load_next_art(cx);
        let now = cx.background_executor().now();
        // Una dirección que caducó en una pausa se busca otra vez; una búsqueda que falló, no.
        let held = (self.upcoming.as_ref()).is_some_and(|u| {
            u.episode == next && u.found.as_ref().is_none_or(|found| !found.stale(now))
        });
        if held {
            self.open_ahead(cx);
        } else {
            self.search_next(next, cx);
        }
        self.offer_episodes(cx);
    }

    fn search_next(&mut self, episode: Episode, cx: &mut Context<Self>) {
        let (Ok(service), Some(played), Watch::Episode(series, _)) =
            (&self.service, &self.current, &self.watch)
        else {
            return;
        };
        let (service, played, series) = (service.clone(), played.clone(), series.clone());
        let next = episode.clone();
        #[cfg(test)]
        let delays = self.delays.clone();
        let search = cx.spawn(async move |this, cx| {
            let found = search(
                service,
                series,
                next,
                played,
                #[cfg(test)]
                delays,
                cx,
            )
            .await;
            this.update(cx, |view, _| {
                if let Some(upcoming) = &mut view.upcoming {
                    upcoming.found = found;
                }
            })
            .ok();
        });
        self.upcoming = Some(Upcoming {
            episode,
            found: None,
            ahead: None,
            _search: search,
        });
    }

    /// Solo otro archivo del torrent que ya se ve, y con el motor ya encendido (CA-81.2).
    fn open_ahead(&mut self, cx: &mut Context<Self>) {
        let panel = self.torrents.read(cx);
        let (Engine::On, Some(torrents)) = (panel.engine(), panel.torrents()) else {
            return;
        };
        let (Some(upcoming), Some(played)) = (&mut self.upcoming, &self.current) else {
            return;
        };
        let (None, Some(found), StreamSource::Torrent(current)) =
            (&upcoming.ahead, &upcoming.found, &played.source)
        else {
            return;
        };
        let StreamSource::Torrent(file) = &found.stream.source else {
            return;
        };
        if !file.info_hash.eq_ignore_ascii_case(&current.info_hash) {
            return;
        }
        upcoming.ahead = Some(open(torrents, file.clone(), cx));
    }
}

fn open(torrents: Torrents, file: TorrentFile, cx: &mut Context<MovieView>) -> Ahead {
    let stop = Arc::new(AtomicBool::new(false));
    let (flag, wanted) = (stop.clone(), file.clone());
    let executor = cx.background_executor().clone();
    let source = cx.background_executor().spawn(async move {
        match torrents.prepare(&wanted, &flag) {
            Ok(source) => Ok(Held(Some(source), executor)),
            Err(error) => {
                tracing::warn!(
                    category = category(&error),
                    "no se pudo preparar el siguiente episodio"
                );
                Err(error)
            }
        }
    });
    Ahead {
        file,
        stop: Stop(stop),
        source,
    }
}

/// Pregunta a los addons hasta que haya con qué seguir a `played`, con la regla de HU-78 y sin
/// esperar a los demás. `None` si no lo hay.
async fn search(
    service: ListStreams,
    series: Title,
    episode: Episode,
    played: Stream,
    #[cfg(test)] delays: Vec<Duration>,
    cx: &mut AsyncApp,
) -> Option<Found> {
    let background = cx.background_executor().clone();
    let preparing = service.clone();
    let query = background
        .spawn(async move { preparing.prepare(&series, Some(&episode)) })
        .await
        .inspect_err(|error| tracing::warn!(%error, "no se pudo buscar el siguiente episodio"))
        .ok()?;
    let query = Arc::new(query);
    let mut report = query.report();
    let mut unanswered: Vec<usize> = (0..query.len()).collect();
    let mut replies: FuturesUnordered<_> = (0..query.len())
        .map(|addon| {
            let (service, query) = (service.clone(), query.clone());
            #[cfg(test)]
            let delay = delays.get(addon).copied().unwrap_or_default();
            #[cfg(test)]
            let timer = background.clone();
            background.spawn(async move {
                #[cfg(test)]
                timer.timer(delay).await;
                (addon, service.ask(&query, addon))
            })
        })
        .collect();
    while let Some((addon, result)) = replies.next().await {
        if let Err(error) = &result {
            tracing::warn!(%error, "un addon no dio fuentes del siguiente episodio");
        }
        unanswered.retain(|&waiting| waiting != addon);
        if let Some(slot) = report.addons.get_mut(addon) {
            slot.result = result;
        }
        if unanswered.is_empty() {
            service.record(&report);
        }
        if let Some(stream) = report.continuation(&played) {
            return Some(Found {
                query,
                report,
                unanswered,
                stream,
                at: background.now(),
            });
        }
    }
    None
}
