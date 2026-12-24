//! Captura del progreso de una reproducción, con la huella de la fuente y nunca su dirección.

use application::{ManageProgress, PlaybackInfo, PlaybackState, Player, ProgressEntry, SavedTitle};
use domain::ProfileId;
use std::time::{Duration, Instant};

const SAVE_EVERY: Duration = Duration::from_secs(5);
const SEEK_TIMEOUT: Duration = Duration::from_secs(10);
const SEEK_TOLERANCE_SECS: f64 = 5.;

struct PendingSeek {
    target: f64,
    deadline: Instant,
}

impl PendingSeek {
    fn reached(&self, info: &PlaybackInfo) -> bool {
        info.position_secs
            .is_some_and(|position| (position - self.target).abs() <= SEEK_TOLERANCE_SECS)
    }
}

/// Guarda el progreso de lo que se reproduce y lo retoma donde se dejó.
pub(crate) struct PlaybackProgress {
    service: ManageProgress,
    profile: ProfileId,
    entry: ProgressEntry,
    resume: Option<f64>,
    pending_seek: Option<PendingSeek>,
    sample: Option<(f64, Option<f64>)>,
    saved: Option<(f64, Option<f64>)>,
    last_save: Instant,
}

impl PlaybackProgress {
    /// Empieza a seguir un título, o su episodio `(temporada, número)`. `resume` es la posición
    /// desde la que seguir y `source`, la huella de la fuente.
    pub fn new(
        (service, profile): (ManageProgress, ProfileId),
        title: SavedTitle,
        episode: Option<(u16, u16)>,
        (resume, source): (Option<f64>, Option<String>),
        now: Instant,
    ) -> Self {
        Self {
            service,
            profile,
            entry: ProgressEntry {
                title,
                season: episode.map(|(season, _)| season),
                episode: episode.map(|(_, number)| number),
                position_secs: 0.,
                duration_secs: None,
                updated_at_ms: 0,
                watched: false,
                source,
            },
            resume: resume.filter(|position| *position > 0. && position.is_finite()),
            pending_seek: None,
            sample: None,
            saved: None,
            last_save: now,
        }
    }

    /// Retoma la posición pendiente y guarda el progreso cada cierto tiempo.
    pub fn update(&mut self, player: &dyn Player, info: &PlaybackInfo, now: Instant) {
        if matches!(info.state, PlaybackState::Playing | PlaybackState::Paused)
            && let Some(position) = self.resume.take()
        {
            player.seek_to(position);
            self.pending_seek = Some(PendingSeek {
                target: position,
                deadline: now + SEEK_TIMEOUT,
            });
            return;
        }
        if self
            .pending_seek
            .as_ref()
            .is_some_and(|seek| now < seek.deadline && !seek.reached(info))
        {
            return;
        }
        self.pending_seek = None;
        let reached_threshold = self.capture(info);
        if reached_threshold || now.duration_since(self.last_save) >= SAVE_EVERY {
            self.last_save = now;
            self.save();
        }
    }

    /// Guarda la última posición al terminar.
    pub fn finish(&mut self, info: Option<&PlaybackInfo>) {
        if let Some(info) = info
            && self
                .pending_seek
                .as_ref()
                .is_none_or(|seek| seek.reached(info))
        {
            self.capture(info);
        }
        self.save();
    }

    /// Por dónde va, aunque aún no se haya llegado a saltar ahí.
    pub fn position(&self) -> Option<f64> {
        self.resume
            .or_else(|| self.pending_seek.as_ref().map(|seek| seek.target))
            .or_else(|| Some(self.entry.position_secs).filter(|position| *position > 0.))
    }

    /// Empieza de nuevo desde el principio.
    pub fn restart(&mut self, now: Instant) {
        self.resume = None;
        self.pending_seek = None;
        self.sample = None;
        self.saved = None;
        self.last_save = now;
    }

    fn capture(&mut self, info: &PlaybackInfo) -> bool {
        let duration = info
            .duration_secs
            .filter(|value| value.is_finite() && *value > 0.)
            .or_else(|| self.sample.and_then(|(_, duration)| duration));
        let position = match info.state {
            // Mientras salta o espera datos, `time-pos` ya da el destino sin haber llegado.
            PlaybackState::Playing | PlaybackState::Paused
                if self.resume.is_none() && info.buffering.is_none() =>
            {
                info.position_secs
            }
            PlaybackState::Ended => duration.or(info.position_secs),
            _ => None,
        };
        // Un medio que todavía no avanzó no reemplaza una posición ya guardada.
        let Some(position) = position.filter(|value| {
            value.is_finite() && (*value > 0. || (*value == 0. && self.sample.is_some()))
        }) else {
            return false;
        };
        self.sample = Some((position, duration));
        self.entry.position_secs = position;
        self.entry.duration_secs = duration;
        let newly_watched = !self.entry.watched && self.entry.is_watched();
        self.entry.watched |= newly_watched;
        newly_watched
    }

    fn save(&mut self) {
        let Some(sample) = self.sample.filter(|sample| Some(*sample) != self.saved) else {
            return;
        };
        self.entry.updated_at_ms = chrono::Utc::now().timestamp_millis();
        match self.service.save(self.profile, &self.entry) {
            Ok(()) => self.saved = Some(sample),
            Err(error) => tracing::warn!(%error, "no se pudo guardar el progreso"),
        }
    }
}
