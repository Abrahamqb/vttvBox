//! Monitor de recursos (HU-119): qué gasta la aplicación mientras se ve un vídeo.

use super::view::PlayerView;
use crate::system::{Meter, Usage};
use crate::theme;
use application::VideoStats;
use gpui::{
    App, Context, Div, FontWeight, Global, SharedString, Task, div, prelude::*, px, relative, rems,
};
use std::collections::VecDeque;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(1);
/// Segundos que cuenta: el último minuto.
const HISTORY: usize = 60;

/// Si el reproductor lo ofrece, y si el panel está abierto. Abierto sigue así en el vídeo
/// siguiente, hasta cerrar la aplicación.
#[derive(Clone, Copy, Default)]
pub(crate) struct Monitor {
    offered: bool,
    open: bool,
}

impl Global for Monitor {}

impl Monitor {
    /// Está encendido en Configuración. Apagado mientras no se encienda.
    pub(crate) fn offered(cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|it| it.offered)
    }

    /// Lo enciende o lo apaga.
    pub(crate) fn offer(offered: bool, cx: &mut App) {
        cx.default_global::<Self>().offered = offered;
    }

    pub(super) fn open(cx: &App) -> bool {
        cx.try_global::<Self>()
            .is_some_and(|it| it.offered && it.open)
    }

    pub(super) fn toggle(cx: &mut App) {
        let monitor = cx.default_global::<Self>();
        monitor.open = monitor.offered && !monitor.open;
    }
}

/// Lo último que se leyó.
#[derive(Default)]
pub(crate) struct Readings {
    video: Option<VideoStats>,
    pub(super) usage: Usage,
    /// Fotogramas perdidos en cada segundo, el más reciente al final.
    lost: VecDeque<u32>,
}

impl Readings {
    fn count(&mut self, video: Option<VideoStats>) {
        let before = self.video.as_ref().map_or(0, |video| video.lost);
        let total = video.as_ref().map_or(before, |video| video.lost);
        // El reproductor vuelve a contar desde cero con cada medio.
        let new = total.checked_sub(before).unwrap_or(total);
        if self.lost.len() == HISTORY {
            self.lost.pop_front();
        }
        self.lost.push_back(u32::try_from(new).unwrap_or(u32::MAX));
        self.video = video;
    }
}

/// Lee una vez por segundo. Las pérdidas se cuentan también con el panel cerrado, para que al
/// abrirlo diga lo que acaba de pasar; el equipo solo se mide con el panel abierto.
pub(super) fn watch(cx: &mut Context<PlayerView>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let mut meter: Option<Meter> = None;
        loop {
            cx.background_executor().timer(EVERY).await;
            let Ok(open) = this.update(cx, |view, cx| {
                view.readings.count(view.player.stats());
                Monitor::open(cx)
            }) else {
                break;
            };
            if !open {
                meter = None;
                continue;
            }
            let last = meter.take();
            let read = cx.background_executor().spawn(async move {
                let mut meter = last.unwrap_or_else(Meter::new);
                let usage = meter.read();
                (meter, usage)
            });
            let (used, usage) = read.await;
            meter = Some(used);
            let shown = this.update(cx, |view, cx| {
                view.readings.usage = usage;
                cx.notify();
            });
            if shown.is_err() {
                break;
            }
        }
    })
}

/// `1080p a 24 fps`. Una película ancha de 1920×800 también es de 1080p.
fn video_line(video: &VideoStats) -> String {
    let lines = video.height.max((video.width * 9).div_ceil(16));
    let size = if [480, 576, 720, 1080, 1440, 2160, 4320].contains(&lines) {
        format!("{lines}p")
    } else {
        format!("{}×{}", video.width, video.height)
    };
    match video.fps {
        Some(fps) => format!("{size} a {fps:.0} fps"),
        None => size,
    }
}

/// El códec y el método: `HEVC, D3D11VA`.
fn technologies(video: &VideoStats) -> String {
    let codec = video.codec.as_deref().map(|codec| match codec {
        "h264" => "H.264".to_owned(),
        "mpeg2video" => "MPEG-2".to_owned(),
        "mpeg4" => "MPEG-4".to_owned(),
        other => other.to_uppercase(),
    });
    // La copia a memoria del render por CPU no cambia quién decodifica.
    let method = match video.decoder.as_deref() {
        None => "sin aceleración".to_owned(),
        Some(name) => match name.trim_end_matches("-copy") {
            "videotoolbox" => "VideoToolbox".to_owned(),
            "vaapi" => "VA-API".to_owned(),
            other => other.to_uppercase(),
        },
    };
    codec.map_or_else(|| method.clone(), |codec| format!("{codec}, {method}"))
}

fn memory_line(bytes: u64) -> String {
    let mb = bytes as f64 / (1024. * 1024.);
    if mb < 1000. {
        format!("{mb:.0} MB")
    } else {
        format!("{:.1} GB", mb / 1024.).replace('.', ",")
    }
}

/// Filas de nombre y valor; un nombre largo sigue en otra línea.
fn rows(list: Vec<(&'static str, String)>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .children(list.into_iter().map(|(name, value)| {
            div()
                .flex()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .text_color(theme::text_secondary())
                        .child(name),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_right()
                        .child(SharedString::from(value)),
                )
        }))
}

/// Un punto por segundo y una barra donde se perdieron fotogramas.
fn strip(lost: &VecDeque<u32>) -> Div {
    let most = lost.iter().copied().max().unwrap_or(0).max(1);
    let missing = HISTORY - lost.len();
    let seconds = std::iter::repeat_n(0, missing).chain(lost.iter().copied());
    div()
        .h(px(26.))
        .flex()
        .items_end()
        .justify_between()
        .debug_selector(|| "player-monitor-strip".into())
        .children(seconds.map(|lost| {
            if lost == 0 {
                div().size(px(2.)).bg(theme::text_disabled())
            } else {
                let share = lost as f32 / most as f32;
                div().w(px(3.)).h(px(6. + 20. * share)).bg(theme::warning())
            }
        }))
}

impl PlayerView {
    /// El panel, si está abierto y ya hay algo que decir.
    pub(super) fn monitor_panel(&self, cx: &App) -> Option<Div> {
        let Readings { video, usage, lost } = &self.readings;
        let video = video.as_ref().filter(|_| Monitor::open(cx))?;
        let total: u64 = lost.iter().map(|&lost| u64::from(lost)).sum();
        let title = match total {
            0 => "Sin fotogramas perdidos".to_owned(),
            1 => "1 fotograma perdido".to_owned(),
            _ => format!("{total} fotogramas perdidos"),
        };
        let mut picture = vec![("Vídeo", video_line(video))];
        let decoder = match video.decoder {
            Some(_) => &usage.video_adapter,
            None => &usage.processor,
        };
        picture.extend(decoder.clone().map(|name| ("Decodificación", name)));
        picture.push(("Tecnologías", technologies(video)));
        let percent = |share: f64| format!("{share:.0} %");
        let machine: Vec<_> = [
            ("Procesador", usage.cpu.map(percent)),
            ("Gráfica", usage.gpu.map(percent)),
            ("Memoria", usage.memory.map(memory_line)),
        ]
        .into_iter()
        .filter_map(|(name, value)| Some((name, value?)))
        .collect();
        let head = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_color(theme::text_secondary())
                    .child("en el último minuto"),
            );
        // Sin `id`: los clics siguen siendo del vídeo.
        Some(
            div()
                .absolute()
                .top(rems(4.25))
                .left_6()
                .w(rems(22.5))
                // En Televisión con la ventana mínima, la tarjeta del siguiente episodio empieza ahí.
                .max_w(relative(0.4))
                .p_3()
                .rounded(px(12.))
                .border_1()
                .border_color(theme::glass_border())
                .bg(theme::glass_panel())
                .text_sm()
                .font_features(theme::features(true))
                .flex()
                .flex_col()
                .gap_3()
                .debug_selector(|| "player-monitor-panel".into())
                .child(head)
                .when(total > 0, |panel| panel.child(strip(lost)))
                .child(rows(picture))
                .when(!machine.is_empty(), |panel| panel.child(rows(machine))),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(lost: u64) -> VideoStats {
        VideoStats {
            width: 1920,
            height: 1080,
            lost,
            ..VideoStats::default()
        }
    }

    #[test]
    fn losses_are_counted_by_second_and_forgotten_after_a_minute() {
        let mut readings = Readings::default();
        for total in [0, 3, 3, 5] {
            readings.count(Some(stats(total)));
        }
        assert_eq!(readings.lost, [0, 3, 0, 2]);
        // Sin lectura no se inventa nada; otro medio vuelve a contar desde cero.
        readings.count(None);
        readings.count(Some(stats(1)));
        assert_eq!(readings.lost, [0, 3, 0, 2, 0, 1]);
        for _ in 0..HISTORY {
            readings.count(Some(stats(1)));
        }
        assert_eq!(readings.lost.len(), HISTORY);
        assert_eq!(readings.lost.iter().sum::<u32>(), 0);
    }

    #[test]
    fn the_lines_name_the_size_the_codec_and_the_method() {
        let video = |width, height, fps| VideoStats {
            width,
            height,
            fps,
            ..VideoStats::default()
        };
        for (video, line) in [
            (video(1920, 1080, Some(23.976)), "1080p a 24 fps"),
            (video(1920, 800, Some(59.94)), "1080p a 60 fps"),
            (video(3840, 2160, None), "2160p"),
            (video(640, 272, Some(25.)), "640×272 a 25 fps"),
        ] {
            assert_eq!(video_line(&video), line);
        }
        let with = |codec: &str, decoder: Option<&str>| VideoStats {
            codec: Some(codec.into()),
            decoder: decoder.map(Into::into),
            ..VideoStats::default()
        };
        for (video, line) in [
            (with("h264", Some("d3d11va")), "H.264, D3D11VA"),
            (with("hevc", Some("d3d11va-copy")), "HEVC, D3D11VA"),
            (with("av1", None), "AV1, sin aceleración"),
            (VideoStats::default(), "sin aceleración"),
        ] {
            assert_eq!(technologies(&video), line);
        }
        assert_eq!(memory_line(310 * 1024 * 1024), "310 MB");
        assert_eq!(memory_line(1536 * 1024 * 1024), "1,5 GB");
    }
}
