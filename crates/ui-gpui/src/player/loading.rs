//! Lo que se ve mientras el vídeo no llega (HU-63, AD-104): la pantalla de apertura y las ondas
//! de los saltos.

use crate::theme;
use crate::widgets::waves::waves;
use gpui::{
    Animation, AnimationExt, App, Div, FontWeight, Image, ObjectFit, SharedString, Stateful,
    Window, accesskit::Role, div, img, prelude::*, relative, rems,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Dentro de este plazo desde el último dato, «llegan datos».
const RECENT: Duration = Duration::from_secs(3);
const LATE: Duration = Duration::from_secs(20);
const SPEED_AFTER: Duration = Duration::from_secs(8);
const SAMPLE: Duration = Duration::from_secs(1);
const STALL_SHOW: Duration = Duration::from_millis(300);
const STALL_HIDE: Duration = Duration::from_millis(150);
/// Fundido con el primer fotograma.
pub(super) const FADE: Duration = Duration::from_millis(200);
const LINE_FADE: Duration = Duration::from_millis(150);
const BIG: f32 = 5.75;
const SMALL: f32 = 2.75;
const TITLE: f32 = 2.25;

/// Lo que se sabe de lo que se va a ver.
pub(crate) struct Cover {
    /// Nombre que se muestra.
    pub title: SharedString,
    /// «Temporada 1 · Episodio 1», o el año de una película.
    pub detail: Option<SharedString>,
    /// La foto que ya tenía la ficha; no se pide ninguna.
    pub art: Option<Arc<Image>>,
    /// Es un episodio y no una película.
    pub episode: bool,
}

/// Lo que dice la pantalla de apertura.
#[derive(Debug, PartialEq)]
pub(super) struct Status {
    pub text: &'static str,
    pub speed: Option<String>,
    /// Lleva demasiado sin llegar nada: se ofrece otra fuente.
    pub late: bool,
    /// Las ondas van seguidas.
    pub fast: bool,
}

/// Lo que va llegando de la apertura en curso.
pub(super) struct Download {
    /// Bytes recibidos; un enlace directo no los da.
    received: Option<Box<dyn Fn() -> Option<u64>>>,
    since: Instant,
    total: u64,
    first: Option<Instant>,
    last: Option<Instant>,
    sample: (Instant, u64),
    /// Bytes por segundo, suavizados.
    speed: Option<f64>,
}

impl Download {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            received: None,
            since: now,
            total: 0,
            first: None,
            last: None,
            sample: (now, 0),
            speed: None,
        }
    }

    pub(super) fn count(&mut self, received: Box<dyn Fn() -> Option<u64>>) {
        // Lo que ya tuviera el torrent no es de esta apertura.
        self.total = received().unwrap_or(0);
        self.sample = (self.since, self.total);
        self.received = Some(received);
    }

    pub(super) fn tick(&mut self, now: Instant) {
        let Some(bytes) = self.received.as_ref().and_then(|received| received()) else {
            return;
        };
        if bytes > self.total {
            self.first.get_or_insert(now);
            self.last = Some(now);
        }
        self.total = bytes;
        let elapsed = now.saturating_duration_since(self.sample.0);
        if elapsed >= SAMPLE {
            let rate = bytes.saturating_sub(self.sample.1) as f64 / elapsed.as_secs_f64();
            if self.first.is_some() {
                self.speed = Some(self.speed.map_or(rate, |old| 0.6 * old + 0.4 * rate));
            }
            self.sample = (now, bytes);
        }
    }

    /// `prepared`: el reproductor ya abrió el medio y solo falta su primer fotograma.
    pub(super) fn status(&self, now: Instant, prepared: bool, episode: bool) -> Status {
        let torrent = self.received.is_some();
        let flowing = self.last.is_some_and(|last| now - last < RECENT);
        let late = !prepared && now - self.last.unwrap_or(self.since) >= LATE;
        let downloading = !late && !prepared && flowing;
        let text = if late {
            "Está tardando más de lo normal"
        } else if prepared {
            "Empieza enseguida"
        } else if !flowing {
            "Conectando"
        } else if episode {
            "Descargando el episodio"
        } else {
            "Descargando la película"
        };
        let speed = self
            .speed
            .filter(|_| downloading && self.first.is_some_and(|at| now - at >= SPEED_AFTER))
            .map(speed);
        Status {
            text,
            speed,
            late,
            fast: !late && (prepared || flowing || !torrent),
        }
    }
}

fn speed(bytes: f64) -> String {
    if bytes >= 1e6 {
        format!("{:.1} MB/s", bytes / 1e6).replace('.', ",")
    } else {
        format!("{:.0} KB/s", bytes / 1e3)
    }
}

/// Espera de datos con el vídeo ya empezado. Varias seguidas son una sola, sin parpadeo.
#[derive(Default)]
pub(super) struct Stall {
    /// Desde cuándo se espera y, si ya hay datos, desde cuándo.
    run: Option<(Instant, Option<Instant>)>,
    pub(super) shown: bool,
}

impl Stall {
    /// `true` si cambia lo que se ve.
    pub(super) fn tick(&mut self, now: Instant, waiting: bool) -> bool {
        let before = self.shown;
        if waiting {
            let (since, ok) = self.run.get_or_insert((now, None));
            *ok = None;
            self.shown |= now - *since >= STALL_SHOW;
        } else if let Some((_, ok)) = &mut self.run
            && now - *ok.get_or_insert(now) >= STALL_HIDE
        {
            *self = Self::default();
        }
        before != self.shown
    }
}

/// Las ondas pequeñas en el centro del fotograma, que no tapan los clics.
pub(super) fn stall() -> Stateful<Div> {
    div()
        .id("player-stall")
        .debug_selector(|| "player-stall".into())
        .role(Role::Status)
        .aria_label(SharedString::from("Cargando"))
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(waves(SMALL, true))
}

/// La pantalla de apertura, sin «volver»: la foto velada, las ondas, el título y su estado.
pub(super) fn screen(
    cover: &Cover,
    status: &Status,
    retry: Option<Stateful<Div>>,
    window: &Window,
    cx: &App,
) -> Div {
    let width = window.viewport_size().width * 0.8;
    let size = theme::title_size(&cover.title, TITLE, width, window, cx);
    let line = match &status.speed {
        Some(speed) => format!("{} · {speed}", status.text),
        None => status.text.to_owned(),
    };
    let art = cover.art.clone().map(|art| {
        [
            img(art)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            div()
                .size_full()
                .debug_selector(|| "player-loading-veil".into())
                .bg(gpui::Rgba {
                    a: 0.72,
                    ..theme::video_bg()
                })
                .into_any_element(),
        ]
        .map(|layer| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .overflow_hidden()
                .child(layer)
        })
    });
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(theme::bg())
        .debug_selector(|| "player-loading".into())
        .children(art.into_iter().flatten())
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .text_center()
                .px_6()
                .child(waves(BIG, status.fast))
                .child(
                    div()
                        .debug_selector(|| "player-loading-title".into())
                        .mt_4()
                        .max_w(width)
                        .text_size(rems(size))
                        .line_height(relative(1.15))
                        .line_clamp(2)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(cover.title.clone()),
                )
                .children(
                    cover
                        .detail
                        .clone()
                        .map(|detail| div().mt_1().child(detail)),
                )
                .child(
                    div()
                        .id("player-status")
                        .debug_selector(|| "player-status".into())
                        .role(Role::Status)
                        // Sin la velocidad, que cambia a cada segundo (CA-63.7).
                        .aria_label(SharedString::from(status.text))
                        .mt_3()
                        .child(div().child(SharedString::from(line)).with_animation(
                            status.text,
                            Animation::new(LINE_FADE),
                            |line, shown| line.opacity(shown),
                        )),
                )
                .children(retry.map(|retry| div().mt_3().child(retry))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    fn counted(start: Instant) -> (Download, Rc<Cell<u64>>) {
        let bytes = Rc::new(Cell::new(0));
        let read = bytes.clone();
        let mut download = Download::new(start);
        download.count(Box::new(move || Some(read.get())));
        (download, bytes)
    }

    #[test]
    fn a_torrent_says_each_phase_and_adds_the_speed_after_eight_seconds() {
        let start = Instant::now();
        let (mut download, bytes) = counted(start);
        let status = download.status(start, false, false);
        assert_eq!((status.text, status.fast), ("Conectando", false));
        for second in 1..=9 {
            bytes.set(second * 3_400_000);
            download.tick(start + secs(second));
            let status = download.status(start + secs(second), false, second % 2 == 0);
            let text = if second % 2 == 0 {
                "Descargando el episodio"
            } else {
                "Descargando la película"
            };
            assert_eq!((status.text, status.fast), (text, true));
            // Los 8 s cuentan desde el primer dato, que llegó en el segundo 1.
            let speed = (second >= 9).then_some("3,4 MB/s");
            assert_eq!(status.speed.as_deref(), speed, "{second}");
        }
        let status = download.status(start + secs(10), true, false);
        assert_eq!((status.text, status.speed), ("Empieza enseguida", None));
        assert_eq!(speed(820_000.), "820 KB/s");
    }

    #[test]
    fn the_delay_notice_counts_from_the_last_data_and_leaves_when_it_arrives() {
        let start = Instant::now();
        let (mut download, bytes) = counted(start);
        bytes.set(1);
        download.tick(start + secs(5));
        assert_eq!(
            download.status(start + secs(8), false, false).text,
            "Conectando"
        );
        assert!(!download.status(start + secs(24), false, false).late);
        let status = download.status(start + secs(25), false, false);
        assert_eq!(status.text, "Está tardando más de lo normal");
        assert!(status.late && !status.fast);
        bytes.set(2);
        download.tick(start + secs(26));
        assert!(!download.status(start + secs(26), false, false).late);
    }

    #[test]
    fn a_direct_link_goes_from_connecting_to_starting_soon() {
        let start = Instant::now();
        let download = Download::new(start);
        let status = download.status(start + secs(19), false, false);
        assert_eq!((status.text, status.fast), ("Conectando", true));
        assert!(download.status(start + secs(20), false, false).late);
        let status = download.status(start + secs(30), true, false);
        assert_eq!((status.text, status.late), ("Empieza enseguida", false));
    }

    #[test]
    fn short_waits_show_nothing_and_close_ones_are_a_single_wait() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut stall = Stall::default();
        for (ms, waiting) in [(0, true), (200, true), (250, false), (400, false)] {
            stall.tick(at(ms), waiting);
            assert!(!stall.shown, "{ms}");
        }
        stall.tick(at(1000), true);
        stall.tick(at(1300), true);
        assert!(stall.shown);
        // Entre dos saltos hay un instante con datos: sigue a la vista.
        stall.tick(at(1400), false);
        assert!(stall.shown);
        stall.tick(at(1500), true);
        stall.tick(at(1600), false);
        stall.tick(at(1750), false);
        assert!(!stall.shown);
    }
}
