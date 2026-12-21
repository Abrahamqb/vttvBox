//! Vista de una película (HU-03) o de un episodio (HU-06, AD-33): sus streams y la
//! reproducción. Sin lógica de negocio: pide los streams a `application` y dibuja los
//! fotogramas que entrega el reproductor.

use crate::addons_panel::button;
use crate::input::{self, Spot};
use crate::theme;
use crate::torrent_panel::{Engine, TorrentPanel};
use crate::widgets::hover;
use application::{
    Connection, ExternalSubtitle, ListStreams, PlaybackInfo, PlaybackState, Player, StreamError,
    StreamsReport, Torrents, Track,
};
use domain::{Episode, Stream, StreamSource, Subtitle, Title, TorrentFile};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{
    ClickEvent, Context, Entity, EventEmitter, FontWeight, RenderImage, ScrollHandle, SharedString,
    Window, div, img, prelude::*, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use std::sync::Arc;
use std::time::Duration;

/// El usuario quiere volver a la vista anterior.
pub struct Back;

/// Lo que se va a ver: una película, o un episodio de una serie (AD-33).
#[derive(Clone)]
pub enum Watch {
    Movie(Title),
    Episode(Title, Episode),
}

impl Watch {
    fn heading(&self) -> String {
        match self {
            Self::Movie(movie) => match movie.year {
                Some(year) => format!("{} ({year})", movie.name),
                None => movie.name.clone(),
            },
            Self::Episode(series, episode) => format!(
                "{} · T{}E{} · {}",
                series.name, episode.season, episode.number, episode.name
            ),
        }
    }

    /// "esta película" o "este episodio", para los mensajes.
    const fn this(&self) -> &'static str {
        match self {
            Self::Movie(_) => "esta película",
            Self::Episode(..) => "este episodio",
        }
    }
}

impl EventEmitter<Back> for MovieView {}

enum StreamsState {
    Loading,
    Failed(String),
    Ready(StreamsReport),
}

pub struct MovieView {
    watch: Watch,
    service: Result<ListStreams, String>,
    streams: StreamsState,
    streams_scroll: ScrollHandle,
    /// Lista de pistas; se renueva con cada reproducción para empezar arriba.
    tracks_scroll: ScrollHandle,
    player: Result<Arc<dyn Player>, String>,
    /// Descripción del stream elegido; `Some` mientras se muestra el reproductor.
    playing: Option<String>,
    frame: Option<Arc<RenderImage>>,
    shown: u64,
    info: PlaybackInfo,
    message: Option<String>,
    /// Cuenta las reproducciones, para descartar un subtítulo que llega cuando ya se eligió otro stream.
    play_id: u64,
    /// Motor de torrents, que se muestra en la cabecera de la ventana.
    torrents: Entity<TorrentPanel>,
    /// Stream de torrent elegido con el motor apagado: se reproduce si el usuario lo activa
    /// (CA-08.3).
    waiting: Option<Stream>,
}

const NEEDS_ENGINE: &str = "Este stream necesita el motor de torrents. Para reproducirlo, acepta \
el aviso de arriba; si no lo aceptas, el motor sigue apagado.";

impl MovieView {
    pub fn new(
        watch: Watch,
        service: Result<ListStreams, String>,
        player: Result<Arc<dyn Player>, String>,
        torrents: Entity<TorrentPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&torrents, |view, panel, cx| view.engine_changed(&panel, cx))
            .detach();
        let streams = match service.clone() {
            Ok(service) => {
                let wanted = watch.clone();
                cx.spawn(async move |this, cx| {
                    // La consulta mide la conexión y decide cuánto esperar a cada addon (AD-25).
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            match &wanted {
                                Watch::Movie(movie) => service.for_movie(movie),
                                Watch::Episode(series, episode) => {
                                    service.for_episode(series, episode)
                                }
                            }
                        })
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
            watch,
            service,
            streams,
            streams_scroll: ScrollHandle::new(),
            tracks_scroll: ScrollHandle::new(),
            player,
            playing: None,
            frame: None,
            shown: 0,
            info: PlaybackInfo::default(),
            message: None,
            play_id: 0,
            torrents,
            waiting: None,
        }
    }

    /// Si el usuario activó el motor tras elegir un torrent, se reproduce; si lo rechazó, la
    /// lista sigue igual (CA-08.3).
    fn engine_changed(&mut self, panel: &Entity<TorrentPanel>, cx: &mut Context<Self>) {
        match panel.read(cx).engine() {
            Engine::On => {
                if let Some(stream) = self.waiting.take() {
                    self.play(&stream, cx);
                }
            }
            Engine::Asking | Engine::Starting => {}
            Engine::Off | Engine::Stopping | Engine::Failed(_) => {
                if self.waiting.take().is_some() {
                    self.message = None;
                }
            }
        }
        cx.notify();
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
        let player = player.clone();
        self.message = None;
        match &stream.source {
            StreamSource::Url(url) => match player.load(url) {
                Ok(()) => {
                    self.started(stream, &player);
                    self.fetch_subtitles(stream, cx);
                }
                Err(error) => self.message = Some(format!("No se pudo reproducir: {error}")),
            },
            StreamSource::Torrent(file) => {
                let panel = self.torrents.read(cx);
                match (panel.engine(), panel.torrents()) {
                    (Engine::On, Some(torrents)) => {
                        self.started(stream, &player);
                        self.message = Some("Buscando el torrent en la red…".into());
                        self.open_torrent(torrents, file.clone(), stream.clone(), player, cx);
                    }
                    _ => {
                        self.waiting = Some(stream.clone());
                        self.message = Some(NEEDS_ENGINE.into());
                        self.torrents.update(cx, |panel, cx| panel.ask(cx));
                    }
                }
            }
        }
        cx.notify();
    }

    fn started(&mut self, stream: &Stream, player: &Arc<dyn Player>) {
        self.playing = Some(describe(stream));
        self.tracks_scroll = ScrollHandle::new();
        self.shown = 0;
        self.info = player.info();
        self.play_id += 1;
    }

    /// Abre el archivo del torrent fuera del hilo de la interfaz (puede tardar hasta conocer
    /// el torrent) y se lo da al reproductor, que lo lee dentro del proceso (AD-34).
    fn open_torrent(
        &self,
        torrents: Torrents,
        file: TorrentFile,
        stream: Stream,
        player: Arc<dyn Player>,
        cx: &mut Context<Self>,
    ) {
        let play_id = self.play_id;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { torrents.open(&file) })
                .await;
            let unused = this
                .update(cx, |view, cx| {
                    if play_id != view.play_id || view.playing.is_none() {
                        return result.ok();
                    }
                    view.message = None;
                    match result {
                        Ok(source) => match player.load_source(source) {
                            // Los subtítulos van después: cargar un medio vacía su cola.
                            Ok(()) => view.fetch_subtitles(&stream, cx),
                            Err(error) => {
                                view.message = Some(format!("No se pudo reproducir: {error}"));
                            }
                        },
                        Err(error) => {
                            tracing::warn!(%error, "no se pudo abrir un torrent");
                            view.message = Some(error.to_string());
                        }
                    }
                    cx.notify();
                    None
                })
                .ok()
                .flatten();
            // Un torrent que ya no se quiere ver se suelta fuera del hilo de la interfaz:
            // al soltarlo, el motor lo quita y borra sus datos.
            if let Some(source) = unused {
                cx.background_executor()
                    .spawn(async move { drop(source) })
                    .await;
            }
        })
        .detach();
    }

    /// Descarga los subtítulos que ofrece el addon para este stream y los añade al
    /// reproductor según llegan (AD-28). El video no espera por ellos.
    fn fetch_subtitles(&self, stream: &Stream, cx: &mut Context<Self>) {
        let (Ok(service), StreamsState::Ready(report)) = (&self.service, &self.streams) else {
            return;
        };
        let (play_id, connection) = (self.play_id, report.connection);
        for subtitle in stream.subtitles.clone() {
            let service = service.clone();
            cx.spawn(async move |this, cx| {
                let wanted = subtitle.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { service.subtitle(&wanted, connection) })
                    .await;
                this.update(cx, |view, cx| {
                    view.subtitle_ready(play_id, &subtitle, result, cx);
                })
                .ok();
            })
            .detach();
        }
    }

    fn subtitle_ready(
        &mut self,
        play_id: u64,
        subtitle: &Subtitle,
        result: Result<String, StreamError>,
        cx: &mut Context<Self>,
    ) {
        if play_id != self.play_id || self.playing.is_none() {
            return;
        }
        let Ok(player) = &self.player else { return };
        match result {
            Ok(text) => player.add_subtitle(ExternalSubtitle {
                text,
                lang: Some(subtitle.lang.clone()).filter(|lang| !lang.is_empty()),
                title: None,
            }),
            Err(error) => {
                tracing::warn!(%error, "no se pudo descargar un subtítulo del addon");
                self.message = Some(format!(
                    "No se pudo descargar un subtítulo del addon: {}",
                    describe_error(&error)
                ));
            }
        }
        cx.notify();
    }

    fn pick_audio(&mut self, id: u32, cx: &mut Context<Self>) {
        let Ok(player) = &self.player else { return };
        player.select_audio(id);
        mark_selected(&mut self.info.audio_tracks, Some(id));
        cx.notify();
    }

    /// `None` oculta los subtítulos (CA-05.4).
    fn pick_subtitle(&mut self, id: Option<u32>, cx: &mut Context<Self>) {
        let Ok(player) = &self.player else { return };
        player.select_subtitle(id);
        mark_selected(&mut self.info.subtitle_tracks, id);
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

    pub(crate) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let scroll = &self.streams_scroll;
        let engine_on = *self.torrents.read(cx).engine() == Engine::On;
        for (i, stream) in report.streams().enumerate() {
            let chosen = stream.clone();
            let torrent = matches!(stream.source, StreamSource::Torrent(_));
            let action = if torrent && !engine_on {
                "Necesita el motor de torrents"
            } else {
                "Reproducir"
            };
            // Tras el título y la línea de conexión: la fila es el hijo `i + 2` de la lista.
            let spot = Spot::new(format!("movie/stream/{i}")).in_list(scroll, i + 2);
            let row = hover::pointer(div().id(("stream", i)))
                .flex()
                .gap_2()
                .items_center()
                .p_2()
                .rounded_md()
                .bg(theme::surface_color())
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
                                .text_color(theme::text_secondary())
                                .child(SharedString::from(origin(stream))),
                        ),
                )
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .bg(if action == "Reproducir" {
                            theme::selection_fill()
                        } else {
                            theme::surface_2()
                        })
                        .border_1()
                        .border_color(if action == "Reproducir" {
                            theme::border()
                        } else {
                            theme::warning()
                        })
                        .child(action),
                );
            rows.push(
                input::clickable(
                    row,
                    if i == 0 { spot.initial() } else { spot },
                    cx,
                    move |view, _: &ClickEvent, _, cx| view.play(&chosen, cx),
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
                    .child(SharedString::from(format!(
                        "Ningún addon instalado ofrece streams para {}.",
                        self.watch.this()
                    )))
                    .into_any_element(),
            );
        }
        for (addon, error) in report.failures() {
            notes.push(error_box(format!("{addon}: {}", describe_error(error))).into_any_element());
        }
        div()
            .id("streams")
            .track_scroll(scroll)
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
            .child(
                div()
                    .text_xs()
                    .text_color(theme::text_secondary())
                    .child(SharedString::from(connection_line(report))),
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
                .bg(theme::video_bg())
                .child("Cargando…")
                .into_any_element(),
        };
        let pause_label = if self.info.state == PlaybackState::Paused {
            "Reanudar"
        } else {
            "Pausar"
        };
        let video = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(picture)
            .child(
                div()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child(SharedString::from(status_line(&self.info, self.shown))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(input::clickable(
                        button("pause", pause_label, theme::selection_fill()),
                        Spot::new("movie/pause").initial(),
                        cx,
                        |view, _: &ClickEvent, _, cx| view.toggle_pause(cx),
                    ))
                    .child(input::clickable(
                        button("stop", "Detener", theme::surface_2()).text_color(theme::error()),
                        Spot::new("movie/stop"),
                        cx,
                        |view, _: &ClickEvent, window, cx| view.stop(window, cx),
                    )),
            );
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(SharedString::from(chosen.to_owned())),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(video)
                    .child(self.tracks_panel(cx)),
            )
            .into_any_element()
    }

    /// Pistas de audio y de subtítulos del medio en reproducción (HU-04, HU-05).
    fn tracks_panel(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let heading = |text: &'static str| div().font_weight(FontWeight::BOLD).child(text);
        let note = |text: &str| {
            div()
                .text_sm()
                .text_color(theme::text_secondary())
                .child(SharedString::from(text.to_owned()))
                .into_any_element()
        };
        let audio = &self.info.audio_tracks;
        let scroll = self.tracks_scroll.clone();
        // Cada fila es hijo de la lista: tras el título «Audio» (0) vienen las de audio.
        let mut audio_rows: Vec<gpui::AnyElement> = audio
            .iter()
            .enumerate()
            .map(|(n, track)| {
                let id = track.id;
                input::clickable(
                    track_button(("audio", id as usize), track),
                    Spot::new(format!("movie/audio/{id}")).in_list(&scroll, 1 + n),
                    cx,
                    move |view, _: &ClickEvent, _, cx| view.pick_audio(id, cx),
                )
                .into_any_element()
            })
            .collect();
        if audio.is_empty() {
            audio_rows.push(note("Sin pistas de audio."));
        } else if audio.len() == 1 {
            audio_rows.push(note("No hay otras pistas de audio."));
        }
        let subtitles = &self.info.subtitle_tracks;
        let none_selected = subtitles.iter().all(|t| !t.selected);
        let mut subtitle_rows: Vec<gpui::AnyElement> = Vec::new();
        if subtitles.is_empty() {
            subtitle_rows.push(note(&format!(
                "No hay subtítulos disponibles para {}.",
                self.watch.this()
            )));
        } else {
            // Tras las filas de audio, el espacio y el título «Subtítulos».
            let first = audio_rows.len() + 3;
            subtitle_rows.push(
                input::clickable(
                    selectable("sub-off", "Ocultar subtítulos".to_owned(), none_selected),
                    Spot::new("movie/sub/off").in_list(&scroll, first),
                    cx,
                    |view, _: &ClickEvent, _, cx| view.pick_subtitle(None, cx),
                )
                .into_any_element(),
            );
            subtitle_rows.extend(subtitles.iter().enumerate().map(|(n, track)| {
                let id = track.id;
                input::clickable(
                    track_button(("sub", id as usize), track),
                    Spot::new(format!("movie/sub/{id}")).in_list(&scroll, first + 1 + n),
                    cx,
                    move |view, _: &ClickEvent, _, cx| view.pick_subtitle(Some(id), cx),
                )
                .into_any_element()
            }));
        }
        div()
            .id("tracks")
            .track_scroll(&scroll)
            .w(px(260.))
            .max_h(px(480.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .child(heading("Audio"))
            .children(audio_rows)
            .child(div().h(px(8.)))
            .child(heading("Subtítulos"))
            .children(subtitle_rows)
            .into_any_element()
    }
}

impl Render for MovieView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.watch.heading();
        let body = match self.playing.clone() {
            Some(chosen) => self.player_area(&chosen, cx),
            None => self.streams_area(cx),
        };
        let back = Spot::new("movie/back");
        let back = match &self.streams {
            StreamsState::Ready(report) if report.streams().next().is_some() => back,
            _ => back.initial(),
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
                    .child(input::clickable(
                        button("back", "Volver", theme::surface_2()),
                        back,
                        cx,
                        |view, _: &ClickEvent, window, cx| view.back(window, cx),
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

/// Fila elegible de una lista: resaltada si es la que está en uso.
pub fn selectable(
    id: impl Into<gpui::ElementId>,
    label: String,
    selected: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_md()
        .bg(if selected {
            theme::selection_fill()
        } else {
            theme::surface_color()
        })
        .border_1()
        .border_color(if selected {
            theme::accent()
        } else {
            theme::surface_color()
        })
        .cursor_pointer()
        // La fila en uso conserva su color aunque el puntero esté encima.
        .when(!selected, |row| row.hover(|row| row.bg(theme::hover())))
        .text_sm()
        .child(SharedString::from(label))
}

fn track_button(id: impl Into<gpui::ElementId>, track: &Track) -> gpui::Stateful<gpui::Div> {
    selectable(id, track_label(track), track.selected)
}

/// Texto de una pista: título e idioma si los hay, y si viene de un addon.
fn track_label(track: &Track) -> String {
    let base = match (&track.title, &track.lang) {
        (Some(title), Some(lang)) => format!("{title} ({lang})"),
        (Some(name), None) | (None, Some(name)) => name.clone(),
        (None, None) => format!("Pista {}", track.id),
    };
    if track.external {
        format!("{base} · del addon")
    } else {
        base
    }
}

/// Marca como elegida la pista `id` (ninguna con `None`) sin esperar al reproductor, para
/// que la lista responda al clic al instante; el reproductor confirma en su siguiente lectura.
fn mark_selected(tracks: &mut [Track], id: Option<u32>) {
    for track in tracks {
        track.selected = Some(track.id) == id;
    }
}

/// Qué conexión se midió y cuánto se espera por ello a cada addon (AD-25).
fn connection_line(report: &StreamsReport) -> String {
    let speed = match report.mbps {
        Some(mbps) => format!("{mbps:.0} Mbps medidos"),
        None => "sin medida".to_owned(),
    };
    let kind = match report.connection {
        Connection::Stable => "estable",
        Connection::Slow => "lenta o con caídas",
    };
    format!(
        "Conexión {kind} ({speed}): se espera hasta {} s a cada addon.",
        report.connection.addon_wait().as_secs()
    )
}

fn error_box(message: String) -> gpui::Div {
    div()
        .p_2()
        .rounded_md()
        .bg(theme::surface_2())
        .border_1()
        .border_color(theme::error())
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

/// Addon que ofrece el stream y, si es un torrent, que lo es (CA-08.2).
fn origin(stream: &Stream) -> String {
    match stream.source {
        StreamSource::Url(_) => format!("Addon: {}", stream.addon),
        StreamSource::Torrent(_) => format!("Addon: {} · Torrent", stream.addon),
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
    use application::{AddonStreams, AudioInfo};
    use gpui::{TestAppContext, point};

    fn movie(
        id: u64,
        state: StreamsState,
        window: &mut Window,
        cx: &mut Context<MovieView>,
    ) -> MovieView {
        let watch = Watch::Movie(Title {
            id,
            kind: domain::TitleKind::Movie,
            name: format!("Película {id}"),
            year: None,
            synopsis: String::new(),
            poster: None,
        });
        let torrents = cx.new(|_| TorrentPanel::new(Err("sin motor".into())));
        let mut view = MovieView::new(
            watch,
            Err("sin fuentes".into()),
            Err("sin reproductor".into()),
            torrents,
            window,
            cx,
        );
        view.streams = state;
        view
    }

    struct MoviePage {
        movie: Entity<MovieView>,
        consent_requested: bool,
        went_back: bool,
    }

    impl Render for MoviePage {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let activate = input::clickable(
                button("activate", "Activar", theme::selection_fill()),
                Spot::new("torrents/on"),
                cx,
                |page, _, _, _| page.consent_requested = true,
            );
            input::root(div().child(activate).child(self.movie.clone()), cx)
        }
    }

    #[gpui::test]
    fn enter_while_streams_load_goes_back_without_requesting_torrent_consent(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (page, cx) = cx.add_window_view(|window, cx| {
            let movie = cx.new(|cx| movie(1, StreamsState::Loading, window, cx));
            cx.subscribe(&movie, |page: &mut MoviePage, _, _: &Back, _| {
                page.went_back = true
            })
            .detach();
            MoviePage {
                movie,
                consent_requested: false,
                went_back: false,
            }
        });

        cx.simulate_keystrokes("enter");

        page.read_with(cx, |page, _| {
            assert!(page.went_back);
            assert!(!page.consent_requested);
        });
    }

    #[gpui::test]
    fn clicking_back_leaves_the_movie(cx: &mut TestAppContext) {
        let (page, cx) = cx.add_window_view(|window, cx| {
            let movie = cx.new(|cx| movie(1, StreamsState::Loading, window, cx));
            cx.subscribe(&movie, |page: &mut MoviePage, _, _: &Back, _| {
                page.went_back = true
            })
            .detach();
            MoviePage {
                movie,
                consent_requested: false,
                went_back: false,
            }
        });
        let at = cx.update(|_, cx| input::center_for_test("movie/back", cx));

        cx.simulate_click(at, gpui::Modifiers::default());

        page.read_with(cx, |page, _| assert!(page.went_back));
    }

    #[gpui::test]
    fn a_new_movie_starts_at_the_top_of_its_stream_list(cx: &mut TestAppContext) {
        let report = StreamsReport {
            addons: vec![AddonStreams {
                addon: "Prueba".into(),
                result: Ok(vec![
                    Stream {
                        addon: "Prueba".into(),
                        name: "Fuente de prueba".into(),
                        description: String::new(),
                        source: StreamSource::Url("https://example.invalid/video.mp4".into()),
                        subtitles: vec![],
                    };
                    30
                ]),
            }],
            connection: Connection::Stable,
            mbps: None,
        };
        let (page, cx) = cx.add_window_view(|window, cx| MoviePage {
            movie: cx.new(|cx| movie(1, StreamsState::Ready(report.clone()), window, cx)),
            consent_requested: false,
            went_back: false,
        });
        let first_scroll =
            page.read_with(cx, |page, cx| page.movie.read(cx).streams_scroll.clone());
        let offset = point(px(0.), -first_scroll.max_offset().y);
        assert!(offset.y < px(0.));
        first_scroll.set_offset(offset);

        cx.update(|window, cx| {
            page.update(cx, |page, cx| {
                page.movie = cx.new(|cx| movie(2, StreamsState::Ready(report), window, cx));
                cx.notify();
            });
        });
        cx.run_until_parked();

        page.read_with(cx, |page, cx| {
            assert_eq!(
                page.movie.read(cx).streams_scroll.offset(),
                point(px(0.), px(0.))
            );
        });
        assert_eq!(first_scroll.offset(), offset);
    }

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
            ..PlaybackInfo::default()
        };
        assert_eq!(
            status_line(&info, 90),
            "Reproduciendo · 01:05 / 02:00 · audio por wasapi (reloj 65.3 s) · 90 fotogramas dibujados"
        );
        assert!(status_line(&PlaybackInfo::default(), 0).starts_with("Cargando"));
    }

    fn track(id: u32, lang: Option<&str>, title: Option<&str>, external: bool) -> Track {
        Track {
            id,
            lang: lang.map(Into::into),
            title: title.map(Into::into),
            selected: false,
            external,
        }
    }

    #[test]
    fn track_labels_use_title_language_and_origin() {
        assert_eq!(
            track_label(&track(1, Some("spa"), Some("Español"), false)),
            "Español (spa)"
        );
        assert_eq!(track_label(&track(2, Some("eng"), None, false)), "eng");
        assert_eq!(track_label(&track(3, None, None, false)), "Pista 3");
        assert_eq!(
            track_label(&track(4, Some("fra"), None, true)),
            "fra · del addon"
        );
    }

    #[test]
    fn marking_a_track_selects_only_that_one_and_none_clears_all() {
        let mut tracks = vec![track(1, None, None, false), track(2, None, None, false)];
        mark_selected(&mut tracks, Some(2));
        assert_eq!(
            tracks.iter().map(|t| t.selected).collect::<Vec<_>>(),
            [false, true]
        );
        mark_selected(&mut tracks, None);
        assert!(tracks.iter().all(|t| !t.selected));
    }

    #[test]
    fn the_connection_line_says_what_was_measured_and_how_long_it_waits() {
        let report = |connection, mbps| StreamsReport {
            addons: vec![],
            connection,
            mbps,
        };
        assert_eq!(
            connection_line(&report(Connection::Stable, Some(83.6))),
            "Conexión estable (84 Mbps medidos): se espera hasta 10 s a cada addon."
        );
        assert_eq!(
            connection_line(&report(Connection::Slow, None)),
            "Conexión lenta o con caídas (sin medida): se espera hasta 45 s a cada addon."
        );
    }

    #[test]
    fn stream_labels_cope_with_missing_names() {
        let stream = |name: &str, description: &str| Stream {
            addon: "A".into(),
            name: name.into(),
            description: description.into(),
            source: StreamSource::Url(String::new()),
            subtitles: vec![],
        };
        assert_eq!(stream_label(&stream("HLS", "alta")), "HLS: alta");
        assert_eq!(stream_label(&stream("", "alta")), "alta");
        assert_eq!(stream_label(&stream("", "")), "Stream sin nombre");
    }

    #[test]
    fn torrent_streams_say_so() {
        let mut stream = Stream {
            addon: "A".into(),
            name: String::new(),
            description: String::new(),
            source: StreamSource::Url(String::new()),
            subtitles: vec![],
        };
        assert_eq!(origin(&stream), "Addon: A");
        stream.source = StreamSource::Torrent(TorrentFile {
            info_hash: "a".repeat(40),
            file_index: None,
            trackers: vec![],
        });
        assert_eq!(origin(&stream), "Addon: A · Torrent");
    }
}
