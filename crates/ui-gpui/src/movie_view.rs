//! Vista de una película (HU-03): sus streams y la reproducción. Sin lógica de negocio:
//! pide los streams a `application` y dibuja los fotogramas que entrega el reproductor.

use crate::addons_panel::button;
use application::{
    Connection, ListStreams, PlaybackInfo, PlaybackState, Player, StreamError, StreamsReport,
};
use domain::{Stream, Title};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{
    ClickEvent, Context, EventEmitter, FontWeight, RenderImage, SharedString, Window, div, img,
    prelude::*, px, rgb,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use std::sync::Arc;
use std::time::Duration;

/// El usuario quiere volver a las listas.
pub struct Back;

impl EventEmitter<Back> for MovieView {}

enum StreamsState {
    Loading,
    Failed(String),
    Ready(StreamsReport),
}

pub struct MovieView {
    title: Title,
    streams: StreamsState,
    player: Result<Arc<dyn Player>, String>,
    /// Descripción del stream elegido; `Some` mientras se muestra el reproductor.
    playing: Option<String>,
    frame: Option<Arc<RenderImage>>,
    shown: u64,
    info: PlaybackInfo,
    message: Option<String>,
}

impl MovieView {
    pub fn new(
        title: Title,
        service: Result<ListStreams, String>,
        player: Result<Arc<dyn Player>, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let streams = match service {
            Ok(service) => {
                let movie = title.clone();
                cx.spawn(async move |this, cx| {
                    // shortcut: siempre `Stable`; distinguir una conexión lenta (CA-03.6) no
                    // está implementado, ver AD-23.
                    let result = cx
                        .background_executor()
                        .spawn(async move { service.for_movie(&movie, Connection::Stable) })
                        .await;
                    this.update(cx, |view, cx| {
                        view.streams = match result {
                            Ok(report) => StreamsState::Ready(report),
                            Err(error) => {
                                tracing::warn!(%error, "no se pudieron pedir los streams");
                                StreamsState::Failed(format!(
                                    "No se pudieron pedir los streams: {error}"
                                ))
                            }
                        };
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                StreamsState::Loading
            }
            Err(message) => StreamsState::Failed(message),
        };
        if let Ok(player) = &player {
            Self::watch_player(player, window, cx);
        }
        Self {
            title,
            streams,
            player,
            playing: None,
            frame: None,
            shown: 0,
            info: PlaybackInfo::default(),
            message: None,
        }
    }

    /// Dibuja cuando el reproductor avisa de un fotograma (AD-11), no con un temporizador;
    /// y refresca el texto de estado con un temporizador, que no es parte del dibujo.
    fn watch_player(player: &Arc<dyn Player>, window: &Window, cx: &mut Context<Self>) {
        let (tx, mut frames) = mpsc::unbounded::<()>();
        player.on_frame(Box::new(move || {
            tx.unbounded_send(()).ok();
        }));
        cx.spawn_in(window, async move |this, cx| {
            while frames.next().await.is_some() {
                // Si se acumularon avisos, basta un dibujo: el fotograma es el último.
                while frames.try_recv().is_ok() {}
                if this
                    .update_in(cx, |view, window, cx| view.show_frame(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
                if this
                    .update(cx, |view, cx| {
                        if let (Some(_), Ok(player)) = (&view.playing, &view.player) {
                            view.info = player.info();
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn show_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(player) = &self.player else { return };
        let Some(frame) = player.take_frame() else {
            return;
        };
        // Los bytes de libmpv son BGRA, que es el orden que GPUI espera de un `RenderImage`.
        let Some(pixels) = RgbaImage::from_raw(frame.width, frame.height, frame.bgra) else {
            return;
        };
        let image = Arc::new(RenderImage::new(SmallVec::<[Frame; 1]>::from_elem(
            Frame::new(pixels),
            1,
        )));
        // Sin esto, cada imagen reemplazada se queda en el atlas de texturas.
        if let Some(old) = self.frame.replace(image) {
            window.drop_image(old).ok();
        }
        self.shown += 1;
        cx.notify();
    }

    fn play(&mut self, stream: &Stream, cx: &mut Context<Self>) {
        let player = match &self.player {
            Ok(player) => player,
            Err(why) => {
                self.message = Some(format!(
                    "No se puede reproducir: {why}. Pon libmpv-2.dll junto a vttvbox.exe o \
                     define VTTVBOX_LIBMPV con su ruta."
                ));
                cx.notify();
                return;
            }
        };
        self.message = None;
        match player.load(&stream.url) {
            Ok(()) => {
                self.playing = Some(describe(stream));
                self.shown = 0;
                self.info = player.info();
            }
            Err(error) => self.message = Some(format!("No se pudo reproducir: {error}")),
        }
        cx.notify();
    }

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        let Ok(player) = &self.player else { return };
        player.set_paused(self.info.state == PlaybackState::Playing);
        cx.notify();
    }

    /// Detiene la reproducción y vuelve a la lista de streams.
    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(player) = &self.player {
            player.stop();
        }
        self.playing = None;
        self.info = PlaybackInfo::default();
        if let Some(old) = self.frame.take() {
            window.drop_image(old).ok();
        }
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(window, cx);
        cx.emit(Back);
    }

    fn streams_area(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let report = match &self.streams {
            StreamsState::Loading => {
                return div()
                    .child("Pidiendo streams a los addons…")
                    .into_any_element();
            }
            StreamsState::Failed(message) => return error_box(message.clone()).into_any_element(),
            StreamsState::Ready(report) => report,
        };
        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        for (i, stream) in report.streams().enumerate() {
            let chosen = stream.clone();
            rows.push(
                div()
                    .id(("stream", i))
                    .flex()
                    .gap_2()
                    .items_center()
                    .p_2()
                    .rounded_md()
                    .bg(rgb(0x1e2128))
                    .cursor_pointer()
                    .hover(|row| row.bg(rgb(0x2a3040)))
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        view.play(&chosen, cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .child(SharedString::from(stream_label(stream))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x9aa0ab))
                                    .child(SharedString::from(format!("Addon: {}", stream.addon))),
                            ),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(0x2a5a34))
                            .child("Reproducir"),
                    )
                    .into_any_element(),
            );
        }
        let mut notes: Vec<gpui::AnyElement> = Vec::new();
        if report.addons.is_empty() {
            notes.push(
                div()
                    .child("No hay addons instalados, así que no hay streams para mostrar.")
                    .into_any_element(),
            );
        } else if rows.is_empty() {
            notes.push(
                div()
                    .child("Ningún addon instalado ofrece streams para esta película.")
                    .into_any_element(),
            );
        }
        for (addon, error) in report.failures() {
            notes.push(error_box(format!("{addon}: {}", describe_error(error))).into_any_element());
        }
        div()
            .id("streams")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .child("Streams"),
            )
            .children(rows)
            .children(notes)
            .into_any_element()
    }

    fn player_area(&self, chosen: &str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let picture = match &self.frame {
            Some(image) => img(image.clone())
                .w(px(768.))
                .h(px(432.))
                .into_any_element(),
            None => div()
                .w(px(768.))
                .h(px(432.))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x000000))
                .child("Cargando…")
                .into_any_element(),
        };
        let pause_label = if self.info.state == PlaybackState::Paused {
            "Reanudar"
        } else {
            "Pausar"
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(SharedString::from(chosen.to_owned())),
            )
            .child(picture)
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0xb8bcc6))
                    .child(SharedString::from(status_line(&self.info, self.shown))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("pause", pause_label, 0x2f4b7a).on_click(
                            cx.listener(|view, _: &ClickEvent, _, cx| view.toggle_pause(cx)),
                        ),
                    )
                    .child(button("stop", "Detener", 0x5a2a2a).on_click(
                        cx.listener(|view, _: &ClickEvent, window, cx| view.stop(window, cx)),
                    )),
            )
            .into_any_element()
    }
}

impl Render for MovieView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = match self.title.year {
            Some(year) => format!("{} ({year})", self.title.name),
            None => self.title.name.clone(),
        };
        let body = match self.playing.clone() {
            Some(chosen) => self.player_area(&chosen, cx),
            None => self.streams_area(cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(button("back", "Volver", 0x3a3f4b).on_click(
                        cx.listener(|view, _: &ClickEvent, window, cx| view.back(window, cx)),
                    ))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(SharedString::from(name)),
                    ),
            )
            .children(
                self.message
                    .clone()
                    .map(|message| error_box(message).into_any_element()),
            )
            .child(body)
    }
}

fn error_box(message: String) -> gpui::Div {
    div()
        .p_2()
        .rounded_md()
        .bg(rgb(0x4a1d1d))
        .child(SharedString::from(message))
}

fn stream_label(stream: &Stream) -> String {
    match (stream.name.is_empty(), stream.description.is_empty()) {
        (false, false) => format!("{}: {}", stream.name, stream.description),
        (false, true) => stream.name.clone(),
        (true, false) => stream.description.clone(),
        (true, true) => "Stream sin nombre".into(),
    }
}

fn describe(stream: &Stream) -> String {
    format!("{} (addon: {})", stream_label(stream), stream.addon)
}

fn describe_error(error: &StreamError) -> String {
    match error {
        StreamError::TimedOut => "no respondió a tiempo; se dejó de esperar".into(),
        other => format!("falló: {other}"),
    }
}

fn clock(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// Texto de estado de la reproducción. Muestra la salida de audio y su reloj, y cuántos
/// fotogramas se dibujaron, que es con lo que se comprueba que hay imagen y sonido.
fn status_line(info: &PlaybackInfo, shown: u64) -> String {
    let state = match &info.state {
        PlaybackState::Idle | PlaybackState::Loading => "Cargando".to_owned(),
        PlaybackState::Playing => "Reproduciendo".to_owned(),
        PlaybackState::Paused => "En pausa".to_owned(),
        PlaybackState::Ended => "Terminó".to_owned(),
        PlaybackState::Failed(why) => format!("Error de reproducción: {why}"),
    };
    let time = match (info.position_secs, info.duration_secs) {
        (Some(p), Some(d)) => format!(" · {} / {}", clock(p), clock(d)),
        (Some(p), None) => format!(" · {}", clock(p)),
        _ => String::new(),
    };
    let audio = match &info.audio {
        Some(audio) => match audio.clock_secs {
            Some(pts) => format!("audio por {} (reloj {pts:.1} s)", audio.output),
            None => format!("audio por {}", audio.output),
        },
        None => "sin salida de audio".to_owned(),
    };
    format!("{state}{time} · {audio} · {shown} fotogramas dibujados")
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::AudioInfo;

    #[test]
    fn status_line_shows_time_audio_and_frames() {
        let info = PlaybackInfo {
            state: PlaybackState::Playing,
            position_secs: Some(65.4),
            duration_secs: Some(120.0),
            audio: Some(AudioInfo {
                output: "wasapi".into(),
                clock_secs: Some(65.3),
            }),
        };
        assert_eq!(
            status_line(&info, 90),
            "Reproduciendo · 01:05 / 02:00 · audio por wasapi (reloj 65.3 s) · 90 fotogramas dibujados"
        );
        assert!(status_line(&PlaybackInfo::default(), 0).starts_with("Cargando"));
    }

    #[test]
    fn stream_labels_cope_with_missing_names() {
        let stream = |name: &str, description: &str| Stream {
            addon: "A".into(),
            name: name.into(),
            description: description.into(),
            url: String::new(),
        };
        assert_eq!(stream_label(&stream("HLS", "alta")), "HLS: alta");
        assert_eq!(stream_label(&stream("", "alta")), "alta");
        assert_eq!(stream_label(&stream("", "")), "Stream sin nombre");
    }
}
