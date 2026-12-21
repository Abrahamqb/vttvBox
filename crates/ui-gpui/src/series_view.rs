//! Vista de una serie (HU-06, AD-33): temporadas y episodios, y la vista de streams y
//! reproducción del episodio elegido. Sin lógica de negocio: pide los datos a `application`.
//!
//! Al volver desde un episodio esta vista sigue viva, así que conserva la temporada elegida
//! (CA-06.6).

use crate::addons_panel::button;
use crate::input::{self, Spot, actions::Back as BackAction};
use crate::movie_view::{Back, MovieView, Watch, selectable};
use crate::theme;
use crate::torrent_panel::TorrentPanel;
use application::{BrowseCatalog, ListStreams, MetadataError, Player};
use domain::{Episode, Season, Title};
use gpui::{
    ClickEvent, Context, Entity, EventEmitter, FontWeight, SharedString, Window, div, prelude::*,
};
use std::sync::Arc;

impl EventEmitter<Back> for SeriesView {}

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
                .spawn(async move { service.seasons(&wanted) })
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
            episode: None,
        }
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
        input::open_screen(cx);
        let watch = Watch::Episode(self.series.clone(), episode);
        let (streams, player) = (self.streams.clone(), self.player.clone());
        let torrents = self.torrents.clone();
        let view = cx.new(|cx| MovieView::new(watch, streams, player, torrents, window, cx));
        cx.subscribe(&view, |this, _, _: &Back, cx| {
            input::close_screen(cx);
            this.episode = None;
            cx.notify();
        })
        .detach();
        self.episode = Some(view);
        cx.notify();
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
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(seasons.iter().map(|season| {
                let number = season.number;
                input::clickable(
                    selectable(
                        ("season", usize::from(number)),
                        season_label(season),
                        self.season == Some(number),
                    ),
                    Spot::new(format!("series/season/{number}")),
                    cx,
                    move |view, _: &ClickEvent, _, cx| view.pick_season(number, cx),
                )
            }))
            .into_any_element()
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
        let scroll = input::scroll("episodes", cx);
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
                let opened = episode.clone();
                let spot = Spot::new(format!("series/episode/{i}")).in_list(&scroll, i);
                let row = div()
                    .id(("episode", i))
                    .flex_shrink_0()
                    .p_2()
                    .rounded_md()
                    .bg(theme::surface_color())
                    .cursor_pointer()
                    .hover(|row| row.bg(theme::surface_2()))
                    .child(SharedString::from(episode_label(episode)));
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
        let heading = match self.series.year {
            Some(year) => format!("{} ({year})", self.series.name),
            None => self.series.name.clone(),
        };
        div()
            .size_full()
            .on_action(cx.listener(|_, _: &BackAction, _, cx| cx.emit(Back)))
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
                        Spot::new("series/back"),
                        cx,
                        |_, _: &ClickEvent, _, cx| cx.emit(Back),
                    ))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(SharedString::from(heading)),
                    ),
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
        };
        assert_eq!(episode_label(&episode), "4. Piloto");
    }
}
