//! Vista de una serie (HU-06, AD-33): temporadas y episodios, y la vista de streams y
//! reproducción del episodio elegido. Sin lógica de negocio: pide los datos a `application`.
//!
//! Al volver desde un episodio esta vista sigue viva, así que conserva la temporada elegida
//! (CA-06.6).

use crate::input::{self, Spot};
use crate::movie_view::{Back, MovieView, PlaybackChanged, Watch};
use crate::player::view::PlayerView;
use crate::theme;
use crate::torrent_panel::TorrentPanel;
use crate::widgets::continue_row;
use crate::widgets::row::scroll_row;
use crate::widgets::selectable::selectable;
use crate::widgets::{add_to_panel::AddToPanel, button::button};
use application::{
    BrowseCatalog, ListStreams, ManageProgress, MetadataError, Player, ProgressEntry,
};
use domain::{Episode, ProfileId, Season, Title};
use gpui::{
    App, ClickEvent, Context, Entity, EventEmitter, FontWeight, ScrollHandle, SharedString, Window,
    div, prelude::*,
};
use std::sync::Arc;

impl EventEmitter<Back> for SeriesView {}
impl EventEmitter<PlaybackChanged> for SeriesView {}

enum Load<T> {
    Loading,
    Failed(String),
    Ready(T),
}

pub struct SeriesView {
    series: Title,
    catalog: BrowseCatalog,
    streams: Result<ListStreams, String>,
    player: Result<Arc<dyn Player>, String>,
    torrents: Entity<TorrentPanel>,
    seasons: Load<Vec<Season>>,
    /// Temporada elegida y sus episodios.
    season: Option<u16>,
    episodes: Load<Vec<Episode>>,
    seasons_scroll: ScrollHandle,
    /// Desplazamiento de los episodios; se renueva con cada temporada para empezar arriba.
    episodes_scroll: ScrollHandle,
    progress: Option<(ManageProgress, ProfileId)>,
    saved: Vec<ProgressEntry>,
    add_to: AddToPanel,
    /// Episodio abierto, que ocupa el lugar de temporadas y episodios.
    episode: Option<Entity<MovieView>>,
}

impl SeriesView {
    pub fn new(
        series: Title,
        catalog: BrowseCatalog,
        streams: Result<ListStreams, String>,
        player: Result<Arc<dyn Player>, String>,
        torrents: Entity<TorrentPanel>,
        cx: &mut Context<Self>,
    ) -> Self {
        let (service, wanted) = (catalog.clone(), series.clone());
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    service
                        .details(wanted.kind, wanted.id)
                        .map(|details| details.seasons)
                })
                .await;
            this.update(cx, |view, cx| view.seasons_loaded(result, cx))
                .ok();
        })
        .detach();
        Self {
            series,
            catalog,
            streams,
            player,
            torrents,
            seasons: Load::Loading,
            season: None,
            episodes: Load::Loading,
            seasons_scroll: ScrollHandle::new(),
            episodes_scroll: ScrollHandle::new(),
            progress: None,
            saved: Vec::new(),
            add_to: AddToPanel::default(),
            episode: None,
        }
    }

    pub(crate) fn track_progress(&mut self, progress: Option<(ManageProgress, ProfileId)>) {
        self.progress = progress;
        self.reload_progress();
    }

    fn reload_progress(&mut self) {
        if let Some((service, profile)) = &self.progress {
            match service.for_title(*profile, self.series.kind, self.series.id) {
                Ok(entries) => self.saved = entries,
                Err(error) => tracing::warn!(%error, "no se pudo leer el progreso de la serie"),
            }
        }
    }

    fn saved_episode(&self, episode: &Episode) -> Option<&ProgressEntry> {
        self.saved.iter().find(|entry| {
            entry.season == Some(episode.season) && entry.episode == Some(episode.number)
        })
    }

    /// Con las temporadas cargadas se elige la primera, para que haya episodios a la vista.
    fn seasons_loaded(
        &mut self,
        result: Result<Vec<Season>, MetadataError>,
        cx: &mut Context<Self>,
    ) {
        self.seasons = match result {
            Ok(seasons) => {
                if let Some(first) = seasons.first() {
                    self.pick_season(first.number, cx);
                }
                Load::Ready(seasons)
            }
            Err(error) => {
                tracing::warn!(%error, "no se pudieron cargar las temporadas");
                Load::Failed(format!("No se pudieron cargar las temporadas: {error}"))
            }
        };
        cx.notify();
    }

    fn pick_season(&mut self, number: u16, cx: &mut Context<Self>) {
        self.season = Some(number);
        self.episodes = Load::Loading;
        self.episodes_scroll = ScrollHandle::new();
        let (service, series) = (self.catalog.clone(), self.series.clone());
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.episodes(&series, number) })
                .await;
            this.update(cx, |view, cx| {
                // Si mientras tanto se eligió otra temporada, esta respuesta ya no sirve.
                if view.season != Some(number) {
                    return;
                }
                view.episodes = match result {
                    Ok(episodes) => Load::Ready(episodes),
                    Err(error) => {
                        tracing::warn!(%error, "no se pudieron cargar los episodios");
                        Load::Failed(format!("No se pudieron cargar los episodios: {error}"))
                    }
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Vuelve un paso: cierra el episodio abierto (deteniéndolo) o la serie.
    pub(crate) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.episode.clone() {
            Some(episode) => episode.update(cx, |view, cx| view.back(window, cx)),
            None => cx.emit(Back),
        }
    }

    fn open_episode(&mut self, episode: Episode, window: &mut Window, cx: &mut Context<Self>) {
        input::open_screen(window, cx);
        let resume = self
            .saved_episode(&episode)
            .filter(|entry| !entry.is_watched())
            .map(|entry| entry.position_secs);
        let watch = Watch::Episode(self.series.clone(), episode);
        let (streams, player) = (self.streams.clone(), self.player.clone());
        let torrents = self.torrents.clone();
        let view = cx.new(|cx| {
            let mut view = MovieView::new(watch, streams, player, torrents, window, cx);
            view.track_progress(self.progress.clone(), resume);
            view
        });
        cx.subscribe(&view, |this, _, _: &Back, cx| {
            input::close_screen(cx);
            this.episode = None;
            this.reload_progress();
            cx.notify();
        })
        .detach();
        cx.subscribe(&view, |_, _, _: &PlaybackChanged, cx| {
            cx.emit(PlaybackChanged)
        })
        .detach();
        view.update(cx, MovieView::open_sources);
        self.episode = Some(view);
        cx.notify();
    }

    pub(crate) fn playback<'a>(&'a self, cx: &'a App) -> Option<&'a Entity<PlayerView>> {
        self.episode.as_ref()?.read(cx).playback()
    }

    fn seasons_row(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let seasons = match &self.seasons {
            Load::Loading => return div().child("Cargando temporadas…").into_any_element(),
            Load::Failed(message) => return error_box(message.clone()),
            Load::Ready(seasons) if seasons.is_empty() => {
                return div()
                    .child("Esta serie no tiene temporadas con episodios.")
                    .into_any_element();
            }
            Load::Ready(seasons) => seasons,
        };
        let items = seasons.iter().enumerate().map(|(ix, season)| {
            let number = season.number;
            input::clickable(
                selectable(
                    ("season", usize::from(number)),
                    season_label(season),
                    self.season == Some(number),
                ),
                Spot::new(format!("series/season/{number}")).in_list(&self.seasons_scroll, ix),
                cx,
                move |view, _: &ClickEvent, _, cx| view.pick_season(number, cx),
            )
            .flex_shrink_0()
            // Un nombre más ancho que la fila se parte en líneas: si no, su centro nunca
            // llega a verse y Enter solo lo desplazaría sin activarlo.
            .max_w_full()
            .into_any_element()
        });
        scroll_row("seasons", &self.seasons_scroll, items).into_any_element()
    }

    fn episodes_list(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.season.is_none() {
            return div().into_any_element();
        }
        let episodes = match &self.episodes {
            Load::Loading => return div().child("Cargando episodios…").into_any_element(),
            Load::Failed(message) => return error_box(message.clone()),
            Load::Ready(episodes) if episodes.is_empty() => {
                return div()
                    .child("Esta temporada no tiene episodios.")
                    .into_any_element();
            }
            Load::Ready(episodes) => episodes,
        };
        let scroll = self.episodes_scroll.clone();
        div()
            .id("episodes")
            .track_scroll(&scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .children(episodes.iter().enumerate().map(|(i, episode)| {
                let saved = self.saved_episode(episode);
                let opened = episode.clone();
                let spot = Spot::new(format!("series/episode/{i}")).in_list(&scroll, i);
                let row = theme::pointer(div().id(("episode", i)))
                    .flex_shrink_0()
                    .p_2()
                    .rounded_md()
                    .bg(theme::surface_color())
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(SharedString::from(episode_label(episode)))
                    .children(saved.filter(|entry| entry.watched).map(|_| {
                        div()
                            .debug_selector(|| "episode-watched".into())
                            .text_sm()
                            .text_color(theme::accent())
                            .child("✓ Visto")
                    }))
                    .children(saved.and_then(continue_row::bar));
                input::clickable(
                    row,
                    if i == 0 { spot.initial() } else { spot },
                    cx,
                    move |view, _: &ClickEvent, window, cx| {
                        view.open_episode(opened.clone(), window, cx);
                    },
                )
            }))
            .into_any_element()
    }
}

impl Render for SeriesView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(episode) = &self.episode {
            return div().size_full().child(episode.clone());
        }
        let (add_button, add_panel) = self
            .add_to
            .render(&self.series, cx, |view| &mut view.add_to);
        // Sin episodios a la vista el foco de partida es «Volver», no el botón de la cabecera.
        let back = Spot::new("series/back");
        let back = match &self.episodes {
            Load::Ready(episodes) if !episodes.is_empty() => back,
            _ => back.initial(),
        };
        let heading = match self.series.year {
            Some(year) => format!("{} ({year})", self.series.name),
            None => self.series.name.clone(),
        };
        div()
            .size_full()
            .relative()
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
                        |_, _: &ClickEvent, _, cx| cx.emit(Back),
                    ))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(SharedString::from(heading)),
                    )
                    .child(add_button),
            )
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .child("Temporadas"),
            )
            .child(self.seasons_row(cx))
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .child("Episodios"),
            )
            .child(self.episodes_list(cx))
            .children(add_panel)
    }
}

/// Nombre de la temporada según el proveedor, o "Temporada <n>" si no tiene.
fn season_label(season: &Season) -> String {
    if season.name.is_empty() {
        format!("Temporada {}", season.number)
    } else {
        season.name.clone()
    }
}

fn episode_label(episode: &Episode) -> String {
    format!("{}. {}", episode.number, episode.name)
}

fn error_box(message: String) -> gpui::AnyElement {
    div()
        .p_3()
        .rounded_md()
        .bg(theme::surface_2())
        .border_1()
        .border_color(theme::error())
        .child(message)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::MetadataProvider;
    use domain::TitleDetails;
    use domain::TitleKind;
    use gpui::{TestAppContext, point, px};

    /// Proveedor que solo conoce las temporadas (o su fallo) y 40 episodios por temporada.
    struct Seasons(Result<Vec<Season>, MetadataError>);

    impl MetadataProvider for Seasons {
        fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
            Err(MetadataError::Unavailable("prueba".into()))
        }
        fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
            Err(MetadataError::Unavailable("prueba".into()))
        }
        fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
            Ok(None)
        }
        fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, MetadataError> {
            Ok(TitleDetails {
                title: Title {
                    id,
                    kind,
                    name: String::new(),
                    year: None,
                    synopsis: String::new(),
                    poster: None,
                },
                backdrop: None,
                genres: vec![],
                runtime_minutes: None,
                directors: vec![],
                cast: vec![],
                recommendations: vec![],
                season_count: None,
                seasons: self.0.clone()?,
            })
        }
        fn episodes(&self, _: u64, season: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok((1..=40)
                .map(|number| Episode {
                    season,
                    number,
                    name: format!("Episodio {number}"),
                    runtime_minutes: None,
                    thumbnail: None,
                })
                .collect())
        }
    }

    struct SeriesPage {
        series: Entity<SeriesView>,
        consent_requested: bool,
        went_back: bool,
    }

    impl Render for SeriesPage {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            // Como el botón del motor de torrents, que va antes que la serie en la cabecera.
            let activate = input::clickable(
                button("activate", "Activar", theme::selection_fill()),
                Spot::new("torrents/on"),
                cx,
                |page, _, _, _| page.consent_requested = true,
            );
            input::root(
                div().size_full().child(activate).child(self.series.clone()),
                cx,
            )
        }
    }

    fn season(number: u16) -> Season {
        Season {
            number,
            name: String::new(),
            episode_count: 40,
        }
    }

    fn series_page(
        seasons: Result<Vec<Season>, MetadataError>,
    ) -> impl FnOnce(&mut Window, &mut Context<SeriesPage>) -> SeriesPage {
        move |_, cx| {
            let torrents = cx.new(|_| TorrentPanel::new(Err("sin motor".into())));
            let title = Title {
                id: 1,
                kind: TitleKind::Series,
                name: "Serie de prueba".into(),
                year: None,
                synopsis: String::new(),
                poster: None,
            };
            let catalog = BrowseCatalog::new(Arc::new(Seasons(seasons)));
            let series = cx.new(|cx| {
                SeriesView::new(
                    title,
                    catalog,
                    Err("sin fuentes".into()),
                    Err("sin reproductor".into()),
                    torrents,
                    cx,
                )
            });
            cx.subscribe(&series, |page: &mut SeriesPage, _, _: &Back, _| {
                page.went_back = true;
            })
            .detach();
            SeriesPage {
                series,
                consent_requested: false,
                went_back: false,
            }
        }
    }

    #[gpui::test]
    fn enter_on_a_series_without_episodes_goes_back_instead_of_asking_for_torrents(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let failure = MetadataError::Unavailable("sin red".into());
        let (page, cx) = cx.add_window_view(series_page(Err(failure)));

        cx.simulate_keystrokes("enter");

        page.read_with(cx, |page, _| {
            assert!(page.went_back);
            assert!(!page.consent_requested);
        });
    }

    #[gpui::test]
    fn clicking_back_leaves_the_series(cx: &mut TestAppContext) {
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1)])));
        cx.run_until_parked();
        let at = cx.update(|_, cx| input::center_for_test("series/back", cx));

        cx.simulate_click(at, gpui::Modifiers::default());

        page.read_with(cx, |page, _| assert!(page.went_back));
    }

    #[gpui::test]
    fn a_season_with_a_very_long_name_is_still_activated_by_enter(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let long = Season {
            name: "Una temporada con un nombre larguísimo ".repeat(40),
            ..season(2)
        };
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1), long])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        cx.update(|window, cx| input::focus_for_test("series/season/2", window, cx));

        cx.simulate_keystrokes("enter");

        assert_eq!(series.read_with(cx, |view, _| view.season), Some(2));
    }

    #[gpui::test]
    fn a_new_season_starts_its_episodes_at_the_top(cx: &mut TestAppContext) {
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1), season(2)])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        let scroll = series.read_with(cx, |view, _| view.episodes_scroll.clone());
        scroll.set_offset(point(px(0.), -scroll.max_offset().y));
        assert!(scroll.offset().y < px(0.));

        series.update(cx, |view, cx| view.pick_season(2, cx));
        cx.run_until_parked();

        let scroll = series.read_with(cx, |view, _| view.episodes_scroll.clone());
        assert_eq!(scroll.offset(), point(px(0.), px(0.)));
    }

    #[gpui::test]
    fn the_episodes_show_progress_and_the_watched_mark_only_for_the_active_profile(
        cx: &mut TestAppContext,
    ) {
        use application::{ProfileStore, SavedTitle};
        use infra_store::SqliteStore;
        use std::path::Path;

        let store = Arc::new(SqliteStore::open(Path::new(":memory:")).unwrap());
        let ana = store.insert("Ana").unwrap().id;
        let luis = store.insert("Luis").unwrap().id;
        let service = ManageProgress::new(store);
        service
            .save(
                ana,
                &ProgressEntry {
                    title: SavedTitle {
                        kind: domain::TitleKind::Series,
                        id: 1,
                        name: "Serie de prueba".into(),
                        poster: None,
                    },
                    season: Some(0),
                    episode: Some(1),
                    position_secs: 90.,
                    duration_secs: Some(100.),
                    updated_at_ms: 1,
                    watched: false,
                },
            )
            .unwrap();

        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(0)])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        for (profile, shown) in [(ana, true), (luis, false)] {
            series.update(cx, |series, cx| {
                series.track_progress(Some((service.clone(), profile)));
                cx.notify();
            });
            cx.run_until_parked();
            assert_eq!(cx.debug_bounds("episode-watched").is_some(), shown);
            assert_eq!(cx.debug_bounds("progress-bar").is_some(), shown);
        }
    }

    #[test]
    fn season_and_episode_labels() {
        let named = Season {
            number: 0,
            name: "Especiales".into(),
            episode_count: 2,
        };
        assert_eq!(season_label(&named), "Especiales");
        let unnamed = Season {
            name: String::new(),
            number: 3,
            ..named
        };
        assert_eq!(season_label(&unnamed), "Temporada 3");
        let episode = Episode {
            season: 1,
            number: 4,
            name: "Piloto".into(),
            runtime_minutes: None,
            thumbnail: None,
        };
        assert_eq!(episode_label(&episode), "4. Piloto");
    }
}
