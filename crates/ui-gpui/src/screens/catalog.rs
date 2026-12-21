//! Pantalla principal: listas de películas y series, y la ficha abierta.

mod browse;

use self::browse::Browse;
use crate::compose::Services;
use crate::input::{self, Spot, actions::GoBack};
use crate::movie_view::{Back, MovieView, OpenTitle, PlaybackChanged, Watch};
use crate::screens::library::{self, Library};
use crate::screens::search::Search;
use crate::screens::series::SeriesView;
use crate::screens::sources;
use crate::settings::addons::{self, AddonsPanel};
use crate::settings::{self, Section, TMDB_NOTICE};
use crate::shell::{self, Destination};
use crate::theme;
use crate::torrent_panel::{self, Engine, TorrentPanel};
use application::ProgressEntry;
use application::{
    BrowseCatalog, Catalog, DiscoverCatalog, DisplayMode, ListStreams, ManageSettings,
    MetadataError, Player,
};
use domain::{Profile, Title, TitleKind};
use gpui::{
    ClickEvent, Context, Entity, EventEmitter, FontWeight, Image, ImageFormat, ScrollHandle,
    SharedString, Window, div, img, prelude::*, px,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

enum State {
    Loading,
    Failed(String),
    Ready(Catalog),
}

/// La persona pidió cambiar de perfil desde su avatar (CA-23.5).
pub struct SwitchProfile;

impl EventEmitter<SwitchProfile> for CatalogView {}

pub struct CatalogView {
    profile: Profile,
    service: Option<BrowseCatalog>,
    state: State,
    pub(super) posters: HashMap<String, Arc<Image>>,
    /// Pósters que pidió la rejilla, del más antiguo al más nuevo, para liberar los viejos.
    poster_order: VecDeque<String>,
    requested: HashSet<String>,
    inflight: usize,
    /// Películas y Series: género, títulos cargados y posición (HU-21).
    movies: Browse,
    series: Browse,
    discover: Result<DiscoverCatalog, String>,
    addons: Entity<AddonsPanel>,
    movies_scroll: ScrollHandle,
    series_scroll: ScrollHandle,
    streams: Result<ListStreams, String>,
    player: Result<Arc<dyn Player>, String>,
    torrents: Entity<TorrentPanel>,
    /// Película o serie abierta, que ocupa el lugar de las listas.
    opened: Option<Opened>,
    /// Fichas que quedan debajo de la abierta, tras elegir un título de «Más como esta».
    trail: Vec<Opened>,
    destination: Destination,
    pub(super) library: Library,
    pub(super) search: Search,
    /// Sección de Configuración, conservada durante la sesión (CA-27.7).
    section: Section,
    /// Modo de pantalla (HU-10), leído al abrir y cambiado sin reiniciar.
    mode: DisplayMode,
    settings: Result<ManageSettings, String>,
}

/// Lo que ocupa el lugar de las listas al elegir un título.
#[derive(Clone)]
enum Opened {
    Movie(Entity<MovieView>),
    Series(Entity<SeriesView>),
}

impl CatalogView {
    pub fn new(services: Services, profile: Profile, cx: &mut Context<Self>) -> Self {
        let Services {
            catalog: service,
            discover,
            search,
            store,
            player,
            torrents,
        } = services;
        let (addons, streams, settings, progress) = match store {
            Ok(store) => (
                Ok(store.addons),
                store.streams,
                Ok(store.settings),
                Ok(store.progress),
            ),
            Err(error) => (
                Err(error.clone()),
                Err(error.clone()),
                Err(error.clone()),
                Err(error),
            ),
        };
        let mode = settings
            .as_ref()
            .ok()
            .and_then(|settings| settings.display_mode().ok())
            .unwrap_or_default();
        let addons = cx.new(|cx| AddonsPanel::new(addons, cx));
        let torrents = cx.new(|_| TorrentPanel::new(torrents));
        let (service, state) = match service {
            Ok(service) => (Some(service), State::Loading),
            Err(message) => (None, State::Failed(message)),
        };
        if let Some(service) = service.clone() {
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { service.load() })
                    .await;
                this.update(cx, |view, cx| view.loaded(result, cx)).ok();
            })
            .detach();
        }
        // Al cerrar la vista o cambiar de perfil se liberan las imágenes decodificadas.
        cx.on_release(|view, cx| {
            for (_, image) in view.posters.drain() {
                image.remove_asset(cx);
            }
        })
        .detach();
        Self {
            library: Library::new(progress, profile.id),
            search: Search::new(search, cx),
            profile,
            service,
            state,
            posters: HashMap::new(),
            poster_order: VecDeque::new(),
            requested: HashSet::new(),
            inflight: 0,
            movies: Browse::new(),
            series: Browse::new(),
            discover,
            addons,
            movies_scroll: ScrollHandle::new(),
            series_scroll: ScrollHandle::new(),
            streams,
            player,
            torrents,
            opened: None,
            trail: Vec::new(),
            destination: Destination::Home,
            section: Section::default(),
            mode,
            settings,
        }
    }

    /// Aplica el modo al instante y lo guarda; si no se puede guardar, rige esta sesión.
    fn set_mode(&mut self, mode: DisplayMode, cx: &mut Context<Self>) {
        self.mode = mode;
        if let Err(error) = self
            .settings
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|s| s.set_display_mode(mode).map_err(|error| error.to_string()))
        {
            tracing::warn!(%error, "no se pudo guardar el modo de pantalla");
        }
        cx.notify();
    }

    /// Elegir un destino de la barra cierra la ficha abierta (CA-09.3). El foco se queda en el
    /// elemento de la barra que se eligió: el origen de la ficha ya no tiene a dónde volver.
    fn go(&mut self, to: Destination, cx: &mut Context<Self>) {
        if self.opened.take().is_some() {
            input::forget_screen(cx);
        }
        for _ in self.trail.drain(..) {
            input::forget_screen(cx);
        }
        if self.destination == Destination::Library && to != Destination::Library {
            self.library.leave_collections(cx);
        }
        self.destination = to;
        match to {
            Destination::Library => self.library.reload(),
            // CA-22.1: Buscar abre con el campo enfocado.
            Destination::Search => input::focus_initial(cx),
            _ => {}
        }
        cx.notify();
    }

    /// Abre una película (HU-03) o una serie (HU-06) en lugar de las listas.
    pub(super) fn open(&mut self, title: Title, window: &mut Window, cx: &mut Context<Self>) {
        input::open_screen(window, cx);
        self.trail.extend(self.opened.take());
        let (streams, player) = (self.streams.clone(), self.player.clone());
        let torrents = self.torrents.clone();
        let opened = match title.kind {
            TitleKind::Movie => Opened::Movie(self.movie(Watch::Movie(title), None, window, cx)),
            TitleKind::Series => {
                // Las series solo se listan si hay catálogo, así que siempre hay servicio.
                let Some(catalog) = self.service.clone() else {
                    return;
                };
                let series = cx.new(|cx| {
                    let mut series = SeriesView::new(title, catalog, streams, player, torrents, cx);
                    series.track_progress(self.library.progress());
                    series
                });
                cx.subscribe(&series, |this, _, _: &Back, cx| this.close(cx))
                    .detach();
                cx.subscribe(&series, |_, _, _: &PlaybackChanged, cx| cx.notify())
                    .detach();
                cx.subscribe_in(&series, window, |this, _, OpenTitle(title), window, cx| {
                    this.open(title.clone(), window, cx);
                })
                .detach();
                Opened::Series(series)
            }
        };
        self.opened = Some(opened);
        cx.notify();
    }

    fn movie(
        &self,
        watch: Watch,
        resume: Option<f64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<MovieView> {
        let movie = cx.new(|cx| {
            let mut movie = MovieView::new(
                watch,
                self.streams.clone(),
                self.player.clone(),
                self.torrents.clone(),
                window,
                cx,
            );
            movie.track_progress(self.library.progress(), resume);
            movie
        });
        cx.subscribe(&movie, |this, _, _: &Back, cx| this.close(cx))
            .detach();
        cx.subscribe(&movie, |_, _, _: &PlaybackChanged, cx| cx.notify())
            .detach();
        cx.subscribe_in(&movie, window, |this, _, OpenTitle(title), window, cx| {
            this.open(title.clone(), window, cx);
        })
        .detach();
        if let Some(catalog) = self.service.clone() {
            movie.update(cx, |movie, cx| movie.load_details(catalog, cx));
        }
        movie
    }

    pub(super) fn resume(
        &mut self,
        entry: ProgressEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(watch) = Watch::from_progress(&entry) else {
            return;
        };
        input::open_screen(window, cx);
        let position = (!entry.is_watched()).then_some(entry.position_secs);
        let movie = self.movie(watch, position, window, cx);
        movie.update(cx, MovieView::open_from_library);
        self.opened = Some(Opened::Movie(movie));
        cx.notify();
    }

    /// Escape cierra el diálogo superior o vuelve en la ficha activa por el mismo camino
    /// que su botón de volver, que detiene la reproducción.
    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match input::top_dialog(cx) {
            Some(library::COLLECTION_DIALOG) => self.library.dismiss_collection_dialog(cx),
            Some(library::REMOVE) => self.library.dismiss(cx),
            Some(addons::DIALOG) => self.addons.update(cx, |panel, cx| panel.dismiss(cx)),
            Some(torrent_panel::DIALOG) => self.torrents.update(cx, |panel, cx| panel.reject(cx)),
            Some(sources::DIALOG) | None => match self.opened.clone() {
                Some(Opened::Movie(movie)) => movie.update(cx, |view, cx| view.back(window, cx)),
                Some(Opened::Series(series)) => {
                    series.update(cx, |view, cx| view.back(window, cx));
                }
                None if self.destination == Destination::Library
                    && self.library.close_collection(cx) => {}
                None => cx.propagate(),
            },
            Some(_) => cx.propagate(),
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        input::close_screen(cx);
        self.opened = self.trail.pop();
        if self.opened.is_none() && self.destination == Destination::Library {
            self.library.reload();
        }
        cx.notify();
    }

    /// Primera medición de la conexión, con el póster de la primera película (AD-25), y
    /// después la carga de los pósters: medir a la vez que se descargan cuarenta imágenes
    /// daría una velocidad falsa. Al abrir cada película se mide de nuevo.
    fn measure_then_load_posters(&self, catalog: &Catalog, cx: &mut Context<Self>) {
        let catalog = catalog.clone();
        let streams = self.streams.clone().ok();
        let poster = catalog.movies.first().and_then(|t| t.poster.clone());
        cx.spawn(async move |this, cx| {
            if let (Some(streams), Some(poster)) = (streams, poster) {
                cx.background_executor()
                    .spawn(async move {
                        let (connection, mbps) = streams.measure_connection(Some(&poster));
                        tracing::info!(?connection, ?mbps, "conexión medida al arrancar");
                    })
                    .await;
            }
            this.update(cx, |view, cx| view.load_posters(&catalog, cx))
                .ok();
        })
        .detach();
    }

    fn loaded(&mut self, result: Result<Catalog, MetadataError>, cx: &mut Context<Self>) {
        self.state = match result {
            Ok(catalog) => {
                self.measure_then_load_posters(&catalog, cx);
                State::Ready(catalog)
            }
            Err(error) => {
                tracing::error!(%error, "no se pudieron cargar las listas");
                State::Failed(format!("No se pudieron cargar los títulos: {error}"))
            }
        };
        cx.notify();
    }

    fn load_posters(&self, catalog: &Catalog, cx: &mut Context<Self>) {
        let Some(service) = &self.service else { return };
        let urls = catalog.movies.iter().chain(&catalog.series);
        for url in urls.filter_map(|t| t.poster.clone()) {
            let service = service.clone();
            cx.spawn(async move |this, cx| {
                let fetch_url = url.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { service.poster(&fetch_url) })
                    .await;
                match result {
                    Ok(bytes) => {
                        // TMDB sirve los pósters en JPEG.
                        let image = Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes));
                        this.update(cx, |view, cx| {
                            view.posters.insert(url, image);
                            cx.notify();
                        })
                        .ok();
                    }
                    Err(error) => tracing::warn!(%error, "no se pudo cargar un póster"),
                }
            })
            .detach();
        }
    }

    fn column(
        &self,
        id: &'static str,
        heading: &'static str,
        titles: &[Title],
        scroll: &ScrollHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let body = if titles.is_empty() {
            div()
                .child("No hay títulos para mostrar.")
                .into_any_element()
        } else {
            div()
                .id(id)
                .track_scroll(scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2()
                .children(
                    titles
                        .iter()
                        .enumerate()
                        .map(|(i, t)| self.row(i, t, scroll, cx).into_any_element())
                        .collect::<Vec<_>>(),
                )
                .into_any_element()
        };
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xl().font_weight(FontWeight::BOLD).child(heading))
            .child(body)
    }

    /// Fila de un título. Una película se abre para ver sus streams (HU-03) y una serie para
    /// elegir temporada y episodio (HU-06).
    fn row(
        &self,
        index: usize,
        title: &Title,
        scroll: &ScrollHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let poster = title.poster.as_ref().and_then(|url| self.posters.get(url));
        let picture = match poster {
            Some(image) => img(image.clone()).w(px(92.)).h(px(138.)).into_any_element(),
            None => div()
                .w(px(92.))
                .h(px(138.))
                .bg(theme::surface_2())
                .into_any_element(),
        };
        let name = match title.year {
            Some(year) => format!("{} ({year})", title.name),
            None => title.name.clone(),
        };
        let opened = title.clone();
        let id = match title.kind {
            TitleKind::Movie => "movie",
            TitleKind::Series => "series",
        };
        // La primera película es el foco de partida de la pantalla (CA-11.5).
        let first_movie = index == 0 && title.kind == TitleKind::Movie;
        let spot = Spot::new(format!("catalog/{id}/{index}")).in_list(scroll, index);
        let row = theme::pointer(div().id((id, index)))
            .flex()
            .flex_shrink_0()
            .gap_3()
            .p_2()
            .rounded_md()
            .bg(theme::surface_color())
            .child(picture)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().font_weight(FontWeight::BOLD).child(name))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme::text_secondary())
                            .line_clamp(5)
                            .child(SharedString::from(title.synopsis.clone())),
                    ),
            );
        input::clickable(
            row,
            if first_movie { spot.initial() } else { spot },
            cx,
            move |this, _: &ClickEvent, window, cx| this.open(opened.clone(), window, cx),
        )
    }
}

impl CatalogView {
    /// Las dos listas de Inicio (o su estado de carga), hasta que HU-15 las reemplace.
    fn lists(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        match &self.state {
            State::Loading => div().child("Cargando títulos…").into_any_element(),
            State::Failed(message) => div()
                .p_4()
                .rounded_md()
                .bg(theme::surface_2())
                .border_1()
                .border_color(theme::error())
                .child(message.clone())
                .into_any_element(),
            State::Ready(catalog) => div()
                .flex()
                .gap_4()
                .size_full()
                .min_h_0()
                .child(self.column(
                    "movies",
                    "Películas",
                    &catalog.movies,
                    &self.movies_scroll,
                    cx,
                ))
                .child(self.column("series", "Series", &catalog.series, &self.series_scroll, cx))
                .into_any_element(),
        }
    }
}

impl CatalogView {
    #[cfg(test)]
    pub(crate) fn profile_name(&self) -> &str {
        &self.profile.name
    }

    fn switch_profile(&mut self, cx: &mut Context<Self>) {
        let on = match self.torrents.read(cx).engine() {
            Engine::Asking | Engine::Starting | Engine::Stopping => return,
            Engine::On => true,
            Engine::Off | Engine::Failed(_) => false,
        };
        if on {
            let catalog = cx.weak_entity();
            self.torrents.update(cx, |panel, cx| {
                panel.turn_off(
                    move |cx| {
                        catalog.update(cx, |_, cx| cx.emit(SwitchProfile)).ok();
                    },
                    cx,
                );
            });
        } else {
            cx.emit(SwitchProfile);
        }
    }
}

impl Render for CatalogView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Televisión escala la interfaz entera con un factor sobre el rem (diseno.md).
        window.set_rem_size(px(theme::BASE_REM * theme::scale(self.mode)));
        let tv = self.mode == DisplayMode::Television;
        let playback = match &self.opened {
            Some(Opened::Movie(movie)) => movie.read(cx).playback(),
            Some(Opened::Series(series)) => series.read(cx).playback(cx),
            None => None,
        };
        if let Some(player) = playback {
            return div().size_full().child(player.clone());
        }

        let fill = || div().flex_1().min_w_0().min_h_0();
        let in_privacy = self.opened.is_none()
            && self.destination == Destination::Settings
            && self.section == Section::Privacy;
        let screen = match (&self.opened, self.destination) {
            (Some(Opened::Movie(movie)), _) => vec![fill().child(movie.clone())],
            (Some(Opened::Series(series)), _) => vec![fill().child(series.clone())],
            (None, Destination::Settings) => vec![fill().child(settings::screen(
                self.section,
                settings::general::general(self.mode, cx, |this, mode, _, cx| {
                    this.set_mode(mode, cx)
                }),
                &self.addons,
                &self.torrents,
                cx,
                |this, section, _, cx| {
                    this.section = section;
                    cx.notify();
                },
                |this, cx| this.switch_profile(cx),
            ))],
            (None, Destination::Library) => vec![fill().child(self.library.render(cx, Self::open))],
            (None, Destination::Movies) => {
                vec![fill().child(self.browse(TitleKind::Movie, window, cx))]
            }
            (None, Destination::Series) => {
                vec![fill().child(self.browse(TitleKind::Series, window, cx))]
            }
            (None, Destination::Search) => vec![fill().child(self.search_screen(window, cx))],
            (None, Destination::Home) => vec![fill().child(self.lists(cx))],
        };
        let page = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .when(!tv, |title| title.flex_1())
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .child("vttvBox"),
                    )
                    // Privacidad aloja el control; la cabecera lo cede mientras esté a la vista.
                    .children((!in_privacy).then(|| self.torrents.clone()))
                    .child(if tv {
                        // Sin Configuración en la barra: el avatar la abre (C-4).
                        // En televisión la barra cabe a la derecha o baja a una fila propia.
                        shell::topbar(
                            self.destination,
                            &self.profile,
                            cx,
                            |this, to, _, cx| this.go(to, cx),
                            |this, _, _, cx| this.go(Destination::Settings, cx),
                        )
                        .ml_auto()
                    } else {
                        div().child(shell::avatar(&self.profile, cx, |this, _, _, cx| {
                            this.switch_profile(cx)
                        }))
                    }),
            )
            .child(div().flex_1().min_h_0().flex().gap_4().children(screen))
            .child(
                div()
                    .text_xs()
                    .text_color(theme::text_secondary())
                    .child("Metadatos e imágenes: TMDB (The Movie Database).")
                    .child(TMDB_NOTICE),
            );
        let rail =
            div()
                .flex_none()
                .h_full()
                .flex()
                .items_center()
                .pl_4()
                .children((!tv).then(|| {
                    shell::sidebar(self.destination, cx, |this, to, _, cx| this.go(to, cx))
                }));
        input::root(
            div()
                .size_full()
                .on_action(cx.listener(|this, _: &GoBack, window, cx| this.back(window, cx)))
                .flex()
                .bg(theme::bg())
                .text_color(theme::text())
                .child(rail)
                .child(page),
            cx,
        )
    }
}

#[cfg(test)]
#[path = "catalog/history_tests.rs"]
mod history_tests;

#[cfg(test)]
mod tests {
    use super::browse::fake;
    use super::*;
    use domain::Addon;
    use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, point};

    fn title(id: u64) -> Title {
        Title {
            id,
            kind: TitleKind::Movie,
            name: format!("Película de prueba {id}"),
            year: None,
            synopsis: String::new(),
            poster: None,
        }
    }

    /// Catálogo con `movies` películas y sin series.
    fn catalog(movies: u64) -> impl FnOnce(&mut Window, &mut Context<CatalogView>) -> CatalogView {
        move |_, cx| {
            let services = Services {
                catalog: Err("sin catálogo".into()),
                discover: Ok(fake::Fake::new(movies).discover()),
                store: Err("sin almacén".into()),
                search: Err("sin búsqueda".into()),
                player: Err("sin reproductor".into()),
                torrents: Err("sin motor".into()),
            };
            let profile = Profile {
                id: domain::ProfileId(1),
                name: "Ana".into(),
            };
            let mut view = CatalogView::new(services, profile, cx);
            view.state = State::Ready(Catalog {
                movies: (0..movies).map(title).collect(),
                series: Vec::new(),
            });
            view
        }
    }

    fn click(key: &str, cx: &mut gpui::VisualTestContext) {
        let at = cx.update(|_, cx| input::center_for_test(key, cx));
        cx.simulate_click(at, Modifiers::default());
    }

    fn focused(key: &str, cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| {
            assert!(input::is_focused(key, window, cx), "foco esperado: {key}");
        });
    }

    #[gpui::test]
    fn the_bar_lists_six_destinations_and_marks_the_chosen_one(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        let destination =
            |cx: &mut gpui::VisualTestContext| catalog.read_with(cx, |view, _| view.destination);
        assert_eq!(destination(cx), Destination::Home);
        for d in Destination::ALL {
            cx.update(|_, cx| {
                assert!(input::is_painted_for_test(
                    &format!("shell/{}", d.key()),
                    cx
                ))
            });
        }

        click("shell/series", cx);
        assert_eq!(destination(cx), Destination::Series);
        cx.update(|_, cx| assert!(!input::is_painted_for_test("catalog/movie/0", cx)));

        // Un destino sin pantalla dice su nombre y la barra sigue visible.
        click("shell/library", cx);
        assert_eq!(destination(cx), Destination::Library);
        cx.update(|_, cx| assert!(input::is_painted_for_test("shell/home", cx)));

        click("shell/movies", cx);
        cx.run_until_parked();
        cx.update(|_, cx| assert!(input::is_painted_for_test("catalog/movie/0", cx)));

        // Con el foco en la barra, Enter elige el destino.
        cx.update(|window, cx| input::focus_for_test("shell/settings", window, cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(destination(cx), Destination::Settings);
    }

    #[gpui::test]
    fn the_bar_is_hidden_while_a_video_plays(cx: &mut TestAppContext) {
        use crate::player::view::{PlayerView, tests::FakePlayer};
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        cx.simulate_keystrokes("enter");
        let Some(Opened::Movie(movie)) = catalog.read_with(cx, |view, _| view.opened.clone())
        else {
            panic!("la ficha no se abrió");
        };
        cx.update(|_, cx| assert!(input::is_painted_for_test("shell/home", cx)));

        let player = cx.update(|window, cx| {
            cx.new(|cx| PlayerView::new("t".into(), Arc::new(FakePlayer::default()), window, cx))
        });
        movie.update(cx, |movie, _| movie.set_playback_for_test(player));
        catalog.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        cx.update(|_, cx| assert!(!input::is_painted_for_test("shell/home", cx)));
    }

    #[gpui::test]
    fn back_from_a_sheet_opened_in_another_destination_restores_its_row(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(2));
        click("shell/movies", cx);
        cx.run_until_parked();
        click("catalog/movie/1", cx);
        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));

        cx.simulate_keystrokes("escape");

        focused("catalog/movie/1", cx);
    }

    #[gpui::test]
    fn choosing_a_destination_closes_the_sheet_and_keeps_focus_on_the_bar(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        cx.simulate_keystrokes("enter");
        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));

        click("shell/series", cx);

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        focused("shell/series", cx);
        // Una ficha nueva vuelve a su propia fila.
        click("shell/movies", cx);
        cx.run_until_parked();
        click("catalog/movie/0", cx);
        cx.simulate_keystrokes("escape");
        focused("catalog/movie/0", cx);
    }

    #[gpui::test]
    fn enter_on_acatalog_row_opens_its_movie(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));

        cx.simulate_keystrokes("enter");

        assert!(catalog.read_with(cx, |view, _| matches!(view.opened, Some(Opened::Movie(_)))));
    }

    #[gpui::test]
    fn escape_closes_only_the_top_dialog(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        ask_to_remove_an_addon(&catalog, cx);
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("addons")));

        let torrents = catalog.read_with(cx, |view, _| view.torrents.clone());
        torrents.update(cx, TorrentPanel::ask);
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("torrents")));

        cx.simulate_keystrokes("escape");

        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("addons")));

        cx.simulate_keystrokes("escape");

        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    }

    #[gpui::test]
    fn enter_on_a_row_scrolled_out_of_view_reveals_it_before_opening(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(30));
        let scroll = catalog.read_with(cx, |view, _| view.movies_scroll.clone());
        // La primera película tiene el foco de partida; la rueda la saca de la vista, una vez
        // aplicado el desplazamiento pendiente de enfocarla.
        cx.update(|window, _| window.refresh());
        scroll.set_offset(point(px(0.), -scroll.max_offset().y));
        cx.update(|window, _| window.refresh());

        cx.simulate_keystrokes("enter");

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        assert_eq!(scroll.offset(), point(px(0.), px(0.)));

        cx.simulate_keystrokes("enter");

        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));
    }

    #[gpui::test]
    fn more_like_this_opens_another_page_and_back_restores_the_card_focus(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(2));
        cx.run_until_parked();
        click("catalog/movie/0", cx);
        let Some(Opened::Movie(first)) = catalog.read_with(cx, |view, _| view.opened.clone())
        else {
            panic!("no se abrió la ficha");
        };
        first.update(cx, |movie, cx| {
            movie.set_details_for_test(crate::movie_view::tests::sample_details(0, 2));
            cx.notify();
        });
        cx.run_until_parked();

        click("movie/more/1", cx);

        let Some(Opened::Movie(second)) = catalog.read_with(cx, |view, _| view.opened.clone())
        else {
            panic!("no se abrió la segunda ficha");
        };
        assert_ne!(first.entity_id(), second.entity_id());
        assert_eq!(catalog.read_with(cx, |view, _| view.trail.len()), 1);

        cx.simulate_keystrokes("escape");

        let Some(Opened::Movie(back)) = catalog.read_with(cx, |view, _| view.opened.clone()) else {
            panic!("no volvió a la ficha anterior");
        };
        assert_eq!(back.entity_id(), first.entity_id());
        focused("movie/more/1", cx);

        cx.simulate_keystrokes("escape");

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        focused("catalog/movie/0", cx);
    }

    #[gpui::test]
    fn closing_a_film_after_a_click_returns_to_the_row_that_was_clicked(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(2));
        cx.run_until_parked();
        let at = cx.update(|_, cx| input::center_for_test("catalog/movie/1", cx));

        // Un clic real enfoca la fila y abre la ficha sin que haya un fotograma entre medias.
        cx.simulate_click(at, Modifiers::default());

        assert!(catalog.read_with(cx, |view, _| matches!(view.opened, Some(Opened::Movie(_)))));

        cx.simulate_keystrokes("escape");

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        cx.update(|window, cx| {
            assert!(input::is_focused("catalog/movie/1", window, cx));
        });
    }

    #[gpui::test]
    fn the_wheel_scrolls_a_vertical_list(cx: &mut TestAppContext) {
        let (catalog, cx) = cx.add_window_view(catalog(30));
        let scroll = catalog.read_with(cx, |view, _| view.movies_scroll.clone());
        cx.update(|window, _| window.refresh());
        assert_eq!(scroll.offset().y, px(0.));

        cx.simulate_event(ScrollEvent {
            position: point(px(150.), px(180.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
            ..ScrollEvent::default()
        });

        assert!(scroll.offset().y < px(0.));
    }

    #[gpui::test]
    fn the_notices_close_with_a_click_on_their_visible_button(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        ask_to_remove_an_addon(&catalog, cx);
        let torrents = catalog.read_with(cx, |view, _| view.torrents.clone());
        torrents.update(cx, TorrentPanel::ask);
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("torrents")));

        // El aviso de arriba se cierra primero; el de debajo queda a la vista.
        for (button, next) in [
            ("torrents/reject", Some("addons")),
            ("addons/decline", None),
        ] {
            let at = cx.update(|_, cx| input::center_for_test(button, cx));
            cx.simulate_click(at, Modifiers::default());
            cx.update(|_, cx| assert_eq!(input::top_dialog(cx), next, "tras {button}"));
        }
    }

    #[gpui::test]
    fn the_removal_notice_starts_on_cancel_and_blocks_the_menu_behind_it(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        ask_to_remove_an_addon(&catalog, cx);
        focused("addons/decline", cx);

        click("settings/about", cx);

        assert_eq!(section(&catalog, cx), Section::Addons);

        // Cerrado el aviso, el mismo clic sí cambia de sección.
        cx.simulate_keystrokes("escape");
        click("settings/about", cx);

        assert_eq!(section(&catalog, cx), Section::About);
    }

    /// Abre Configuración, Addons, y la confirmación de quitar un addon.
    fn ask_to_remove_an_addon(catalog: &Entity<CatalogView>, cx: &mut gpui::VisualTestContext) {
        click("shell/settings", cx);
        click("settings/addons", cx);
        let addons = catalog.read_with(cx, |view, _| view.addons.clone());
        let addon = Addon {
            manifest_url: "https://a.invalid/manifest.json".into(),
            name: "A".into(),
            version: None,
            resources: Vec::new(),
            types: Vec::new(),
        };
        addons.update(cx, |panel, cx| panel.ask_remove(addon, cx));
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("addons")));
    }

    /// Catálogo con un almacén en memoria; `settings` es el mismo en cada apertura.
    fn catalog_with(
        settings: &ManageSettings,
    ) -> impl FnOnce(&mut Window, &mut Context<CatalogView>) -> CatalogView {
        let settings = settings.clone();
        move |_, cx| {
            let database =
                Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
            let store = crate::compose::StoreServices {
                addons: application::ManageAddons::new(
                    Arc::new(infra_addons::StremioAddons),
                    database.clone(),
                ),
                profiles: crate::screens::profiles::service(&[]),
                collections: application::ManageCollections::new(database.clone()),
                progress: application::ManageProgress::new(database),
                settings,
                streams: Err("sin fuentes".into()),
            };
            let services = Services {
                catalog: Err("sin catálogo".into()),
                discover: Err("sin catálogo".into()),
                store: Ok(store),
                search: Err("sin búsqueda".into()),
                player: Err("sin reproductor".into()),
                torrents: Err("sin motor".into()),
            };
            let profile = Profile {
                id: domain::ProfileId(1),
                name: "Ana".into(),
            };
            CatalogView::new(services, profile, cx)
        }
    }

    fn painted(key: &str, cx: &mut gpui::VisualTestContext) -> bool {
        cx.update(|_, cx| input::is_painted_for_test(key, cx))
    }

    #[gpui::test]
    fn the_mode_changes_without_restart_swaps_the_bars_and_persists(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));
        assert!(painted("shell/settings", cx));

        click("shell/settings", cx);
        click("settings/mode-television", cx);

        // Sin reiniciar: la lateral se va y aparece la superior con cinco destinos y el avatar.
        assert!(!painted("shell/settings", cx));
        for key in ["home", "movies", "series", "library", "search", "avatar"] {
            assert!(painted(&format!("shell/{key}"), cx), "falta shell/{key}");
        }
        assert_eq!(settings.display_mode(), Ok(DisplayMode::Television));

        // «Mi lista» abre la Biblioteca y Buscar su destino; el avatar lleva a Configuración (C-4).
        click("shell/library", cx);
        assert_eq!(
            catalog.read_with(cx, |v, _| v.destination),
            Destination::Library
        );
        click("shell/search", cx);
        assert_eq!(
            catalog.read_with(cx, |v, _| v.destination),
            Destination::Search
        );
        click("shell/avatar", cx);
        assert_eq!(
            catalog.read_with(cx, |v, _| v.destination),
            Destination::Settings
        );

        // Se vuelve a Escritorio desde el mismo selector.
        click("settings/mode-desktop", cx);
        assert!(painted("shell/settings", cx));
        assert_eq!(settings.display_mode(), Ok(DisplayMode::Desktop));

        // Una apertura nueva (otra sesión) conserva el último modo elegido (CA-10.5).
        click("settings/mode-television", cx);
        let (reopened, cx) = cx.add_window_view(catalog_with(&settings));
        assert_eq!(
            reopened.read_with(cx, |v, _| v.mode),
            DisplayMode::Television
        );
    }

    #[gpui::test]
    fn the_top_bar_is_walked_with_the_arrows(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        settings.set_display_mode(DisplayMode::Television).unwrap();
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));

        cx.update(|window, cx| input::focus_for_test("shell/home", window, cx));
        for key in ["movies", "series", "library", "search", "avatar"] {
            cx.simulate_keystrokes("right");
            focused(&format!("shell/{key}"), cx);
        }
        cx.simulate_keystrokes("left enter");
        // Buscar abre con el campo enfocado y el teclado en pantalla a la vista (CA-10.3, CA-22.1).
        focused("search/field", cx);
        cx.update(|_, cx| assert!(input::is_painted_for_test("osk/Ñ", cx)));
        assert_eq!(
            catalog.read_with(cx, |v, _| v.destination),
            Destination::Search
        );
    }

    fn section(catalog: &Entity<CatalogView>, cx: &mut gpui::VisualTestContext) -> Section {
        catalog.read_with(cx, |view, _| view.section)
    }

    #[gpui::test]
    fn settings_sections_are_walked_with_mouse_and_keyboard(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        click("shell/settings", cx);
        for s in Section::ALL {
            cx.update(|_, cx| {
                assert!(input::is_painted_for_test(
                    &format!("settings/{}", s.key()),
                    cx
                ))
            });
        }
        assert_eq!(section(&catalog, cx), Section::General);

        click("settings/addons", cx);
        assert_eq!(section(&catalog, cx), Section::Addons);
        cx.update(|_, cx| assert!(input::is_painted_for_test("addons/field", cx)));

        // Flechas y Enter recorren el menú igual que el mando.
        cx.update(|window, cx| input::focus_for_test("settings/addons", window, cx));
        cx.simulate_keystrokes("down enter");
        focused("settings/privacy", cx);
        assert_eq!(section(&catalog, cx), Section::Privacy);
        cx.simulate_keystrokes("down enter");
        assert_eq!(section(&catalog, cx), Section::About);
    }

    #[gpui::test]
    fn the_chosen_section_survives_leaving_and_coming_back(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        click("shell/settings", cx);
        click("settings/about", cx);

        click("shell/movies", cx);
        click("shell/settings", cx);

        assert_eq!(section(&catalog, cx), Section::About);
    }

    #[gpui::test]
    fn the_torrent_control_lives_in_privacy_and_keeps_its_consent(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        let torrents = catalog.read_with(cx, |view, _| view.torrents.clone());
        let engine =
            |cx: &mut gpui::VisualTestContext| torrents.read_with(cx, |p, _| p.engine().clone());
        // Apagado al abrir (CA-07.5) y sin duplicar el control fuera de Privacidad.
        assert_eq!(engine(cx), Engine::Off);
        click("shell/settings", cx);
        click("settings/privacy", cx);
        assert_eq!(engine(cx), Engine::Off);

        torrents.update(cx, TorrentPanel::ask);
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("torrents")));
        cx.update(|_, cx| assert!(input::is_painted_for_test("torrents/accept", cx)));
        assert_eq!(engine(cx), Engine::Asking);

        // Rechazar deja el motor apagado (CA-07.1).
        click("torrents/reject", cx);
        assert_eq!(engine(cx), Engine::Off);

        // Si el aviso se abre con otra sección a la vista, la cabecera sigue alojándolo.
        click("settings/about", cx);
        torrents.update(cx, TorrentPanel::ask);
        cx.run_until_parked();
        cx.update(|_, cx| assert!(input::is_painted_for_test("torrents/reject", cx)));
    }
}
