//! Fuentes de una película (HU-03) o de un episodio (HU-06, AD-33).

use crate::addons_panel::button;
use crate::input::{self, Spot};
use crate::player::view::{PlayerAction, PlayerView};
use crate::theme;
use crate::torrent_panel::{Engine, TorrentPanel};
use application::{
    Connection, ExternalSubtitle, ListStreams, Player, StreamError, StreamsReport, Torrents,
};
use domain::{Episode, Stream, StreamSource, Subtitle, Title, TorrentFile};
use gpui::{
    ClickEvent, Context, Entity, EventEmitter, FontWeight, ScrollHandle, SharedString, Window, div,
    prelude::*,
};
use std::sync::Arc;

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

pub(crate) struct PlaybackChanged;

impl EventEmitter<PlaybackChanged> for MovieView {}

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
    player: Result<Arc<dyn Player>, String>,
    playing: Option<Entity<PlayerView>>,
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
        cx.observe_in(&torrents, window, |view, panel, window, cx| {
            view.engine_changed(&panel, window, cx);
        })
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
        Self {
            watch,
            service,
            streams,
            streams_scroll: ScrollHandle::new(),
            player,
            playing: None,
            message: None,
            play_id: 0,
            torrents,
            waiting: None,
        }
    }

    /// Si el usuario activó el motor tras elegir un torrent, se reproduce; si lo rechazó, la
    /// lista sigue igual (CA-08.3).
    fn engine_changed(
        &mut self,
        panel: &Entity<TorrentPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match panel.read(cx).engine() {
            Engine::On => {
                if let Some(stream) = self.waiting.take() {
                    self.play(&stream, window, cx);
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

    fn play(&mut self, stream: &Stream, window: &mut Window, cx: &mut Context<Self>) {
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
                    self.started(stream, &player, window, cx);
                    self.fetch_subtitles(stream, cx);
                }
                Err(error) => {
                    let message = format!("No se pudo reproducir: {error}");
                    if self.playing.is_some() {
                        self.playback_message(Some(message), cx);
                    } else {
                        self.message = Some(message);
                    }
                }
            },
            StreamSource::Torrent(file) => {
                let panel = self.torrents.read(cx);
                match (panel.engine(), panel.torrents()) {
                    (Engine::On, Some(torrents)) => {
                        let playback = self.started(stream, &player, window, cx);
                        playback.update(cx, PlayerView::wait_for_source);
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

    fn started(
        &mut self,
        stream: &Stream,
        player: &Arc<dyn Player>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<PlayerView> {
        self.play_id += 1;
        if let Some(view) = &self.playing {
            view.update(cx, |view, cx| view.restart(window, cx));
            return view.clone();
        }
        input::open_screen(window, cx);
        let view = cx.new(|cx| PlayerView::new(self.watch.heading(), player.clone(), window, cx));
        let stream = stream.clone();
        cx.subscribe_in(
            &view,
            window,
            move |movie, _, action, window, cx| match action {
                PlayerAction::Back => movie.leave_player(window, cx),
                PlayerAction::Replay => movie.play(&stream, window, cx),
            },
        )
        .detach();
        self.playing = Some(view.clone());
        cx.emit(PlaybackChanged);
        view
    }

    pub(crate) fn playback(&self) -> Option<&Entity<PlayerView>> {
        self.playing.as_ref()
    }

    fn playback_message(&self, message: Option<String>, cx: &mut Context<Self>) {
        if let Some(view) = &self.playing {
            view.update(cx, |view, cx| view.set_message(message, cx));
        }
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
                    let Some(playback) = view.playing.as_ref().filter(|_| play_id == view.play_id)
                    else {
                        return result.ok();
                    };
                    let result = match result {
                        Ok(source) => player
                            .load_source(source)
                            .map_err(|error| format!("No se pudo reproducir: {error}")),
                        Err(error) => {
                            tracing::warn!(%error, "no se pudo abrir un torrent");
                            Err(error.to_string())
                        }
                    };
                    // Cargar un medio vacía la cola de subtítulos.
                    if result.is_ok() {
                        view.fetch_subtitles(&stream, cx);
                    }
                    playback.update(cx, |player, cx| player.source_ready(result, cx));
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
                self.playback_message(
                    Some(format!(
                        "No se pudo descargar un subtítulo del addon: {}",
                        describe_error(&error)
                    )),
                    cx,
                );
            }
        }
        cx.notify();
    }

    fn leave_player(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(window, cx);
        if matches!(self.watch, Watch::Episode(..)) {
            cx.emit(Back);
        }
    }

    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.playing.take() {
            view.update(cx, |view, cx| view.stop(window, cx));
            input::close_screen(cx);
            cx.emit(PlaybackChanged);
            cx.notify();
        }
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
            let row = theme::pointer(div().id(("stream", i)))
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
                    move |view, _: &ClickEvent, window, cx| view.play(&chosen, window, cx),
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
}

impl Render for MovieView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.watch.heading();
        let body = self.streams_area(cx);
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

fn describe_error(error: &StreamError) -> String {
    match error {
        StreamError::TimedOut => "no respondió a tiempo; se dejó de esperar".into(),
        other => format!("falló: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::view::tests::{Call, FakePlayer};
    use application::AddonStreams;
    use gpui::{TestAppContext, point, px};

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
            if let Some(playback) = self.movie.read(cx).playback() {
                return div().size_full().child(playback.clone());
            }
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
    fn replay_reopens_the_source_and_back_stops_and_restores_the_movie(cx: &mut TestAppContext) {
        use application::PlaybackState;

        let player = Arc::new(FakePlayer::default());
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            cx.bind_keys(crate::player::controls::bindings());
        });
        let (page, cx) = cx.add_window_view(|window, cx| {
            let movie = cx.new(|cx| {
                let mut movie = movie(1, StreamsState::Loading, window, cx);
                movie.player = Ok(player.clone());
                movie.play(
                    &Stream {
                        addon: "Prueba".into(),
                        name: "Prueba".into(),
                        description: String::new(),
                        source: StreamSource::Url("http://127.0.0.1/prueba.mp4".into()),
                        subtitles: vec![],
                    },
                    window,
                    cx,
                );
                movie
            });
            MoviePage {
                movie,
                consent_requested: false,
                went_back: false,
            }
        });
        player.info.lock().unwrap().state = PlaybackState::Ended;
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.simulate_keystrokes("left right");
        let replay = cx.debug_bounds("player-pause").unwrap().center();
        cx.simulate_click(replay, gpui::Modifiers::default());
        assert_eq!(*player.calls.lock().unwrap(), [Call::Load, Call::Load]);

        let back = cx.debug_bounds("player-back").unwrap().center();
        cx.simulate_click(back, gpui::Modifiers::default());
        assert_eq!(
            *player.calls.lock().unwrap(),
            [Call::Load, Call::Load, Call::Stop]
        );
        page.read_with(cx, |page, cx| {
            assert!(page.movie.read(cx).playback().is_none())
        });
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
