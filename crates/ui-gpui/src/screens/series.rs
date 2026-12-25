//! Ficha de serie (HU-20, AD-57): fondo y datos de TMDB, temporadas y episodios como tarjetas
//! apaisadas con duración y miniatura si las hay, progreso por episodio (AD-56) y pestañas de
//! reparto y «Más como esta» solo con datos. Reutiliza `screens::movie` (AD-67, AD-70).
//!
//! Al volver desde un episodio esta vista sigue viva, así que conserva la temporada elegida
//! (CA-06.6).

use crate::input::{self, Spot};
use crate::movie_view::{Back, MovieView, OpenAddons, OpenTitle, PlaybackChanged, Watch};
use crate::player::view::PlayerView;
use crate::screens::movie::{Controls, Detail, Show, back_link, runtime};
use crate::theme;
use crate::torrent_panel::TorrentPanel;
use crate::widgets::add_to_panel::AddToPanel;
use crate::widgets::button::{dropdown, primary_button};
use crate::widgets::continue_row::{self, Resume};
use crate::widgets::icon::{self, glyph};
use crate::widgets::row::scroll_row;
use crate::widgets::selectable::selectable;
use crate::widgets::side_panel::{SidePanel, fading_list};
use crate::widgets::skeleton;
use application::{BrowseCatalog, ListStreams, ManageProgress, Player, ProgressEntry};
use domain::{Episode, ProfileId, Season, Title};
use gpui::{
    App, ClickEvent, Context, Entity, EventEmitter, FontWeight, Image, ObjectFit, Pixels,
    ScrollHandle, SharedString, Window, div, img, prelude::*, px, rems,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

impl EventEmitter<Back> for SeriesView {}
impl EventEmitter<OpenAddons> for SeriesView {}
impl EventEmitter<PlaybackChanged> for SeriesView {}
impl EventEmitter<OpenTitle> for SeriesView {}

/// Diálogo de la lista de temporadas.
const SEASONS: &str = "seasons";

enum Load<T> {
    Loading,
    Failed(String),
    Ready(T),
}

/// Pestaña de la ficha; solo existen las que tienen datos.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Episodes,
    Cast,
    More,
}

/// Ficha de una serie, con sus temporadas y el episodio abierto.
pub struct SeriesView {
    series: Title,
    catalog: BrowseCatalog,
    streams: Result<ListStreams, String>,
    player: Result<Arc<dyn Player>, String>,
    torrents: Entity<TorrentPanel>,
    detail: Detail,
    seasons: Load<Vec<Season>>,
    /// Temporada elegida y sus episodios.
    season: Option<u16>,
    seasons_open: bool,
    seasons_scroll: ScrollHandle,
    episodes: Load<Vec<Episode>>,
    /// Listas ya cargadas, por temporada: «Continuar» solo elige entre ellas.
    known: HashMap<u16, Vec<Episode>>,
    /// La temporada a la vista la eligió el progreso, no la persona.
    following: bool,
    thumbnails: HashMap<String, Arc<Image>>,
    failed_thumbnails: HashSet<String>,
    tab: Tab,
    /// Fila de episodios; se renueva con cada temporada para empezar por el primero.
    episodes_scroll: ScrollHandle,
    progress: Option<(ManageProgress, ProfileId)>,
    saved: Vec<ProgressEntry>,
    /// Temporada y episodio elegidos en «Continuar viendo»: mandan sobre el último visto hasta
    /// que se reproduce algo.
    asked: Option<(u16, u16)>,
    add_to: AddToPanel,
    /// Episodio abierto, que ocupa el lugar de la ficha.
    episode: Option<Entity<MovieView>>,
}

impl SeriesView {
    /// Si hay un episodio abierto.
    pub(crate) fn has_episode(&self) -> bool {
        self.episode.is_some()
    }

    /// Crea la ficha de `series` y empieza a cargarla.
    pub fn new(
        series: Title,
        catalog: BrowseCatalog,
        streams: Result<ListStreams, String>,
        player: Result<Arc<dyn Player>, String>,
        torrents: Entity<TorrentPanel>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut detail = Detail::new();
        detail.load(
            catalog.clone(),
            (series.kind, series.id),
            cx,
            |view| &mut view.detail,
            Self::details_loaded,
        );
        Self {
            series,
            catalog,
            streams,
            player,
            torrents,
            detail,
            seasons: Load::Loading,
            season: None,
            seasons_open: false,
            seasons_scroll: ScrollHandle::new(),
            episodes: Load::Loading,
            known: HashMap::new(),
            following: false,
            thumbnails: HashMap::new(),
            failed_thumbnails: HashSet::new(),
            tab: Tab::Episodes,
            episodes_scroll: ScrollHandle::new(),
            progress: None,
            saved: Vec::new(),
            asked: None,
            add_to: AddToPanel::default(),
            episode: None,
        }
    }

    /// Guarda el progreso en ese perfil. `None` no guarda nada.
    pub(crate) fn track_progress(&mut self, progress: Option<(ManageProgress, ProfileId)>) {
        self.progress = progress;
        self.reload_progress();
    }

    /// Abre después el episodio de esa entrada del progreso.
    pub(crate) fn ask_for(&mut self, entry: &ProgressEntry) {
        self.asked = entry.season.zip(entry.episode);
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

    /// El episodio pedido o el último visto, terminado o no: temporada, número y si se terminó.
    fn last_seen(&self) -> Option<(u16, u16, bool)> {
        self.saved
            .iter()
            .filter_map(|entry| Some((entry.season?, entry.episode?, entry)))
            .max_by_key(|&(season, episode, entry)| {
                (self.asked == Some((season, episode)), entry.updated_at_ms)
            })
            .map(|(season, episode, entry)| (season, episode, entry.is_watched()))
    }

    /// Episodios ya emitidos de una temporada cargada.
    fn aired(&self, season: u16) -> impl Iterator<Item = &Episode> {
        self.known
            .get(&season)
            .into_iter()
            .flatten()
            .filter(|e| e.aired)
    }

    fn seasons(&self) -> &[Season] {
        match &self.seasons {
            Load::Ready(seasons) => seasons,
            _ => &[],
        }
    }

    /// La temporada regular que sigue; los especiales (temporada 0) no continúan la historia.
    fn next_season(&self, season: u16) -> Option<u16> {
        let seasons = self.seasons();
        let at = seasons.iter().position(|s| s.number == season)?;
        seasons[at + 1..].iter().map(|s| s.number).find(|&n| n > 0)
    }

    /// El que sigue a ese episodio, si ya se cargó y se emitió.
    fn after(&self, season: u16, number: u16) -> Option<&Episode> {
        let listed = self.known.get(&season)?;
        match listed.iter().find(|e| e.number > number) {
            Some(next) => next.aired.then_some(next),
            None => self.aired(self.next_season(season)?).next(),
        }
    }

    /// La fuente con la que se vio el episodio que va justo antes (HU-75).
    fn source_before(&self, episode: &Episode) -> Option<String> {
        let at = (episode.season, episode.number);
        let entry = self.saved.iter().find(|entry| {
            let next = (entry.season.zip(entry.episode)).and_then(|(s, n)| self.after(s, n));
            next.is_some_and(|next| (next.season, next.number) == at)
        })?;
        entry.source.clone()
    }

    fn loading(&self) -> bool {
        matches!(self.seasons, Load::Loading)
            || (self.season.is_some() && matches!(self.episodes, Load::Loading))
    }

    /// Un episodio a medias cuya temporada no se pudo cargar: con lo guardado basta para seguir.
    fn unlisted(&self, season: u16, number: u16) -> Option<Episode> {
        let entry = (self.saved.iter())
            .filter(|_| !self.loading())
            .find(|entry| entry.season.zip(entry.episode) == Some((season, number)))?;
        match Watch::from_progress(entry)? {
            Watch::Episode(_, episode) => Some(episode),
            Watch::Movie(_) => None,
        }
    }

    /// Episodio del botón principal y si es «Continuar»: el último visto a medias o, si se
    /// terminó, el siguiente. Si no, el primero emitido de la temporada a la vista.
    fn target(&self) -> Option<(Episode, bool)> {
        let resumed = self.last_seen().and_then(|(season, number, watched)| {
            if watched {
                self.after(season, number).cloned()
            } else if self.known.contains_key(&season) {
                self.aired(season).find(|e| e.number == number).cloned()
            } else {
                self.unlisted(season, number)
            }
        });
        match resumed {
            Some(episode) => Some((episode, true)),
            None => self.aired(self.season?).next().map(|e| (e.clone(), false)),
        }
    }

    /// El avance de un episodio a medias; `None` si no se empezó o ya se vio.
    fn half_seen(&self, episode: &Episode) -> Option<Resume> {
        let entry = (self.saved.iter())
            .find(|entry| entry.season.zip(entry.episode) == Some((episode.season, episode.number)))
            .filter(|entry| !entry.is_watched())?;
        continue_row::resume(entry.position_secs, entry.duration_secs)
    }

    /// La temporada con la que se abre la ficha: la del último visto o la primera regular.
    fn opening_season(&self, seasons: &[Season]) -> Option<u16> {
        let seen = self.last_seen().map(|(season, ..)| season);
        let regular = seasons.iter().find(|s| s.number > 0).or(seasons.first());
        seasons
            .iter()
            .find(|s| Some(s.number) == seen)
            .or(regular)
            .map(|s| s.number)
    }

    /// Si por la temporada a la vista ya no se puede continuar, pasa a la siguiente; con la
    /// serie terminada, vuelve a la primera regular.
    fn follow_progress(&mut self, cx: &mut Context<Self>) {
        let (Some(shown), Some((season, number, true))) = (self.season, self.last_seen()) else {
            return;
        };
        let at = |n| self.seasons().iter().position(|s| s.number == n);
        let Some(listed) = self.known.get(&shown) else {
            return;
        };
        let exhausted = if shown == season {
            !listed.iter().any(|e| e.number > number)
        } else {
            at(shown) > at(season) && self.aired(shown).next().is_none()
        };
        if !exhausted {
            return;
        }
        let first = self.seasons().iter().map(|s| s.number).find(|&n| n > 0);
        // Una temporada que ya se vio sin nada emitido no se repite: así no hay ida y vuelta.
        let ahead = self
            .next_season(shown)
            .filter(|&n| !self.known.contains_key(&n) || self.aired(n).next().is_some());
        if let Some(next) = ahead.or(first).filter(|&n| n != shown) {
            self.pick_season(next, cx);
            self.following = true;
        }
    }

    /// Con la ficha cargada se eligen las temporadas y la del progreso o la primera, para que
    /// haya episodios a la vista.
    fn details_loaded(&mut self, result: Result<(), String>, cx: &mut Context<Self>) {
        self.seasons = match (result, self.detail.details()) {
            (Ok(()), Some(details)) => {
                let seasons = details.seasons.clone();
                if let Some(number) = self.opening_season(&seasons) {
                    self.pick_season(number, cx);
                    self.following = true;
                }
                Load::Ready(seasons)
            }
            (Err(message), _) => Load::Failed(message),
            (Ok(()), None) => Load::Ready(vec![]),
        };
        cx.notify();
    }

    fn pick_season(&mut self, number: u16, cx: &mut Context<Self>) {
        self.season = Some(number);
        self.following = false;
        self.episodes = Load::Loading;
        self.episodes_scroll = ScrollHandle::new();
        let (service, series) = (self.catalog.clone(), self.series.clone());
        cx.spawn(async move |this, cx| {
            let fetch = service.clone();
            let result = cx
                .background_executor()
                .spawn(async move { fetch.episodes(&series, number) })
                .await;
            let urls: Vec<String> = result
                .iter()
                .flatten()
                .filter_map(|episode| episode.thumbnail.clone())
                .collect();
            this.update(cx, |view, cx| {
                // Si mientras tanto se eligió otra temporada, esta respuesta ya no sirve.
                if view.season != Some(number) {
                    return;
                }
                view.episodes = match result {
                    Ok(episodes) => {
                        view.known.insert(number, episodes.clone());
                        Load::Ready(episodes)
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no se pudieron cargar los episodios");
                        Load::Failed(crate::messages::metadata(&error, "No se pudieron cargar los episodios. Inténtalo de nuevo en unos minutos.").into())
                    }
                };
                if view.following {
                    view.follow_progress(cx);
                }
                cx.notify();
            })
            .ok();
            let saved = service.clone();
            let urls = cx
                .background_executor()
                .spawn(async move { saved.saved_first(urls) })
                .await;
            for url in urls {
                let (service, wanted) = (service.clone(), url.clone());
                let Ok(bytes) = cx
                    .background_executor()
                    .spawn(async move { service.poster(&wanted) })
                    .await
                else {
                    this.update(cx, |view, cx| {
                        view.failed_thumbnails.insert(url);
                        cx.notify();
                    })
                    .ok();
                    continue;
                };
                let image = Arc::new(crate::widgets::picture(bytes));
                this.update(cx, |view, cx| {
                    view.thumbnails.insert(url, image);
                    cx.notify();
                })
                .ok();
            }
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

    pub(super) fn open_episode(
        &mut self,
        episode: Episode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        input::open_screen(window, cx);
        let before = self.source_before(&episode);
        let watch = Watch::Episode(self.series.clone(), episode);
        let (streams, player) = (self.streams.clone(), self.player.clone());
        let torrents = self.torrents.clone();
        let view = cx.new(|cx| {
            let mut view = MovieView::new(watch, streams, player, torrents, window, cx);
            view.track_progress(self.progress.clone());
            view.came_from(before);
            view.load_details(self.catalog.clone(), cx);
            view
        });
        cx.subscribe(&view, |this, _, _: &Back, cx| {
            input::close_screen(cx);
            this.episode = None;
            this.reload_progress();
            this.follow_progress(cx);
            cx.notify();
        })
        .detach();
        cx.subscribe(&view, |_, _, _: &OpenAddons, cx| cx.emit(OpenAddons))
            .detach();
        cx.subscribe(&view, |this, _, _: &PlaybackChanged, cx| {
            this.asked = None;
            cx.emit(PlaybackChanged)
        })
        .detach();
        view.update(cx, |view, cx| {
            view.borrow_backdrop(&self.detail);
            view.open_sources(cx);
        });
        self.episode = Some(view);
        cx.notify();
    }

    /// Desplazamiento vertical de lo que se ve: la serie o el episodio.
    pub(crate) fn scroll_y(&self, cx: &App) -> Pixels {
        match &self.episode {
            Some(episode) => episode.read(cx).scroll_y(),
            None => self.detail.scroll_y(),
        }
    }

    /// Reproductor abierto, si hay uno.
    pub(crate) fn playback<'a>(&'a self, cx: &'a App) -> Option<&'a Entity<PlayerView>> {
        self.episode.as_ref()?.read(cx).playback()
    }

    /// Selector de temporada: el botón con la elegida abre la lista.
    fn season_picker(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let seasons = match &self.seasons {
            Load::Loading => {
                return skeleton::zone("seasons-loading")
                    .child(skeleton::pill().w(rems(11.)).h(rems(2.)))
                    .into_any_element();
            }
            Load::Failed(message) => {
                return error_box(message.clone())
                    .child(input::clickable(
                        crate::widgets::button::button(
                            "seasons-retry",
                            "Reintentar",
                            theme::surface_2(),
                        ),
                        Spot::new("series/seasons-retry"),
                        cx,
                        |view, _, _, cx| {
                            view.seasons = Load::Loading;
                            view.detail.load(
                                view.catalog.clone(),
                                (view.series.kind, view.series.id),
                                cx,
                                |view| &mut view.detail,
                                Self::details_loaded,
                            );
                            cx.notify();
                        },
                    ))
                    .into_any_element();
            }
            Load::Ready(seasons) if seasons.is_empty() => {
                return div()
                    .child("Esta serie no tiene temporadas con episodios.")
                    .into_any_element();
            }
            Load::Ready(seasons) => seasons,
        };
        let chosen = seasons.iter().find(|s| self.season == Some(s.number));
        let label = chosen.map_or_else(|| "Temporada".into(), season_label);
        let trigger = dropdown("season-picker", label);
        input::clickable(
            trigger,
            Spot::new("series/seasons"),
            cx,
            |view, _: &ClickEvent, _, cx| {
                input::open_dialog(SEASONS, cx);
                view.seasons_open = true;
                cx.notify();
            },
        )
        .into_any_element()
    }

    fn close_seasons(&mut self, cx: &mut Context<Self>) {
        input::close_dialog(SEASONS, cx);
        self.seasons_open = false;
        cx.notify();
    }

    /// Lista de temporadas sobre la ficha; Esc la cierra sin cambiar.
    fn seasons_dialog(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let Load::Ready(seasons) = &self.seasons else {
            return None;
        };
        if !self.seasons_open {
            return None;
        }
        let items: Vec<_> = seasons
            .iter()
            .enumerate()
            .map(|(ix, season)| {
                let number = season.number;
                let chosen = self.season == Some(number);
                let spot = Spot::new(format!("series/season/{number}"))
                    .in_dialog(SEASONS)
                    .in_list(&self.seasons_scroll, ix);
                let count = match season.episode_count {
                    0 => None,
                    1 => Some("1 episodio".to_owned()),
                    count => Some(format!("{count} episodios")),
                };
                let mut name = season_label(season);
                if let Some(count) = &count {
                    name = format!("{name}, {count}");
                }
                input::clickable(
                    selectable(
                        ("season", usize::from(number)),
                        season_label(season),
                        chosen,
                    )
                    .role(gpui::accesskit::Role::Button)
                    .aria_toggled(if chosen {
                        gpui::accesskit::Toggled::True
                    } else {
                        gpui::accesskit::Toggled::False
                    })
                    .flex()
                    .items_center()
                    .debug_selector(move || format!("season-{number}"))
                    .aria_label(name)
                    .flex_shrink_0()
                    .px_3()
                    .py_2()
                    // Con fondo, como en los otros paneles: así se nota dónde se corta la lista.
                    .when(!chosen, |row| row.bg(theme::surface_2()))
                    .children(count.map(|count| {
                        div()
                            .ml_auto()
                            .flex_none()
                            .text_color(theme::text_secondary())
                            .child(count)
                    })),
                    if chosen { spot.initial() } else { spot },
                    cx,
                    move |view, _: &ClickEvent, _, cx| {
                        view.pick_season(number, cx);
                        view.close_seasons(cx);
                    },
                )
            })
            .collect();
        let list = div()
            .id("seasons")
            .debug_selector(|| "seasons-list".into())
            .track_scroll(&self.seasons_scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1p5()
            .children(items);
        Some(
            SidePanel {
                dialog: SEASONS,
                subject: self.series.name.clone(),
                title: "Temporadas",
                close_key: "series/seasons/close",
                note: None,
            }
            .render(
                vec![fading_list(&self.seasons_scroll, list, cx).into_any_element()],
                Self::close_seasons,
                cx,
            ),
        )
    }

    /// Pestañas con datos: Episodios siempre, y Reparto y «Más como esta» si TMDB los entregó.
    /// Son texto subrayado, para no competir con las píldoras de temporada.
    fn tabs(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let tabs = [
            (Tab::Episodes, "Episodios", true),
            (Tab::Cast, "Reparto", self.detail.has_cast()),
            (
                Tab::More,
                self.detail.more_heading(),
                self.detail.has_more(),
            ),
        ];
        if !tabs[1].2 && !tabs[2].2 {
            return Vec::new();
        }
        tabs.into_iter()
            .filter(|tab| tab.2)
            .enumerate()
            .map(|(ix, (tab, label, _))| {
                let on = self.tab == tab;
                let el = theme::pointer(div().id(("tab", ix)))
                    .role(gpui::accesskit::Role::Tab)
                    .aria_label(label)
                    .aria_selected(on)
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_lg()
                    // El texto de la primera empieza en el borde de la columna (CA-57.8).
                    .when(ix == 0, |el| el.ml(rems(-0.5)))
                    .when(on, |el| el.font_weight(FontWeight::SEMIBOLD))
                    .child(label)
                    .child(
                        div()
                            .h(px(3.))
                            .w_full()
                            .when(on, |line| line.bg(theme::ivory())),
                    );
                input::clickable(
                    el,
                    Spot::new(format!("series/tab/{ix}")),
                    cx,
                    move |view, _: &ClickEvent, _, cx| {
                        view.tab = tab;
                        cx.notify();
                    },
                )
                .into_any_element()
            })
            .collect()
    }

    fn episodes_row(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(season) = self.season else {
            return div().into_any_element();
        };
        let episodes = match &self.episodes {
            Load::Loading => return episode_blocks().into_any_element(),
            Load::Failed(message) => {
                return error_box(message.clone())
                    .child(input::clickable(
                        crate::widgets::button::button(
                            "episodes-retry",
                            "Reintentar",
                            theme::surface_2(),
                        ),
                        Spot::new("series/episodes-retry"),
                        cx,
                        move |view, _, _, cx| view.pick_season(season, cx),
                    ))
                    .into_any_element();
            }
            Load::Ready(episodes) if episodes.is_empty() => {
                return div()
                    .child("Esta temporada no tiene episodios.")
                    .into_any_element();
            }
            Load::Ready(episodes) => episodes,
        };
        let cards: Vec<_> = episodes
            .iter()
            .enumerate()
            .map(|(i, episode)| self.episode_card(i, episode, cx))
            .collect();
        div()
            .w_full()
            // El relleno de la tarjeta queda fuera: la miniatura se alinea con las pestañas.
            .child(div().ml(rems(-0.25)).child(scroll_row(
                "episodes",
                &self.episodes_scroll,
                cards,
            )))
            .into_any_element()
    }

    /// Miniatura apaisada con la marca de visto y el avance; debajo, número, nombre y duración.
    fn episode_card(
        &self,
        i: usize,
        episode: &Episode,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let saved = self.saved_episode(episode);
        let opened = episode.clone();
        let image = episode
            .thumbnail
            .as_ref()
            .and_then(|url| self.thumbnails.get(url));
        let pending = image.is_none()
            && (episode.thumbnail.as_ref())
                .is_some_and(|url| !self.failed_thumbnails.contains(url));
        let thumbnail = div()
            .relative()
            .w_full()
            .h(rems(11.25))
            .rounded_md()
            .overflow_hidden()
            .when(!pending, |card| card.bg(theme::surface_2()))
            .children(pending.then(|| skeleton::block().size_full()))
            // Sin miniatura (Cinemeta no la da), la tarjeta dice su número en vez de quedar vacía.
            .when(
                (episode.thumbnail.as_ref()).is_none_or(|url| self.failed_thumbnails.contains(url)),
                |card| {
                    card.flex()
                        .items_center()
                        .justify_center()
                        .text_2xl()
                        .child(SharedString::from(episode.number.to_string()))
                },
            )
            .children(image.map(|image| {
                img(image.clone())
                    .size_full()
                    .rounded_md()
                    .object_fit(ObjectFit::Cover)
            }))
            .children(saved.filter(|entry| entry.watched).map(|_| {
                div()
                    .debug_selector(|| "episode-watched".into())
                    .absolute()
                    .top_2()
                    .right_2()
                    .size_8()
                    .rounded_full()
                    .bg(theme::video_glass())
                    .border_1()
                    .border_color(theme::text())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph(icon::CHECK, theme::text()))
            }))
            .children(
                saved
                    .and_then(continue_row::bar)
                    .map(|bar| div().absolute().bottom_2().left_2().right_2().child(bar)),
            );
        let caption = div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(episode_label(episode))),
            )
            .children(episode.runtime_minutes.map(|minutes| {
                div()
                    .flex_none()
                    .text_sm()
                    .child(SharedString::from(runtime(minutes)))
            }));
        let mut name = episode_label(episode);
        if let Some(minutes) = episode.runtime_minutes {
            name = format!("{name}, {}", runtime(minutes));
        }
        if saved.is_some_and(|entry| entry.watched) {
            name = format!("{name}, visto");
        }
        let card = theme::pointer(div().id(("episode", i)))
            .role(gpui::accesskit::Role::Button)
            .aria_label(name)
            .w(rems(20.5))
            .flex_none()
            .p_1()
            .rounded_lg()
            .flex()
            .flex_col()
            .gap_1()
            .child(thumbnail)
            .child(caption);
        let spot = Spot::new(format!("series/episode/{i}")).in_list(&self.episodes_scroll, i);
        input::clickable(card, spot, cx, move |view, _: &ClickEvent, window, cx| {
            view.open_episode(opened.clone(), window, cx);
        })
        .into_any_element()
    }
}

impl Render for SeriesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(episode) = &self.episode {
            return div().size_full().child(episode.clone());
        }
        let (add_button, add_panel) = self
            .add_to
            .render(&self.series, cx, |view| &mut view.add_to);
        let target = self.target();
        // El foco de partida es el botón principal. Mientras no esté, espera en «Volver», que
        // solo se queda con él si ya se sabe que no habrá episodio.
        let loading = self.loading() || self.detail.waiting();
        let back = Spot::new("series/back");
        let shown = target.is_some() && !self.detail.waiting();
        let back = match (shown.then_some(()), loading) {
            (Some(_), _) => back,
            (None, true) => back.meanwhile(),
            (None, false) => back.initial(),
        };
        let resume = target
            .as_ref()
            .and_then(|(episode, _)| self.half_seen(episode));
        let play = target.map(|(episode, resuming)| {
            let label = if resuming {
                format!("Continuar T{} E{}", episode.season, episode.number)
            } else {
                "Reproducir".into()
            };
            input::clickable(
                primary_button("series-play", label),
                Spot::new("series/play").initial(),
                cx,
                move |view, _: &ClickEvent, window, cx| {
                    view.open_episode(episode.clone(), window, cx);
                },
            )
            .into_any_element()
        });
        // Sin portadas, «También te puede gustar» puede quedarse vacía y perder su pestaña.
        let tab = match self.tab {
            Tab::More if !self.detail.has_more() => Tab::Episodes,
            tab => tab,
        };
        let on_episodes = tab == Tab::Episodes;
        let bar = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            // La pestaña de los relacionados llega tarde y no puede empujar los episodios.
            .when(self.detail.suggested(), |bar| bar.min_h(rems(2.75)))
            .children(self.tabs(cx))
            .children(on_episodes.then(|| {
                div()
                    .ml_auto()
                    .max_w_full()
                    .min_w_0()
                    .child(self.season_picker(cx))
            }));
        let body = div()
            .debug_selector(|| "series-body".into())
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(bar)
            .children(on_episodes.then(|| self.episodes_row(cx)));
        let controls = Controls {
            back: input::clickable(back_link(), back, cx, |_, _: &ClickEvent, _, cx| {
                cx.emit(Back)
            })
            .into_any_element(),
            play: play.unwrap_or_else(|| div().into_any_element()),
            add: Some(add_button.into_any_element()),
            resume,
            body: Some(body.into_any_element()),
            show: match tab {
                Tab::Episodes => Show::Nothing,
                Tab::Cast => Show::Cast,
                Tab::More => Show::More,
            },
        };
        let page = self.detail.render(
            &self.series,
            controls,
            window,
            cx,
            |_, title, _, cx| cx.emit(OpenTitle(title)),
            |view| &mut view.detail,
        );
        div()
            .size_full()
            .relative()
            .child(page)
            .children(self.seasons_dialog(cx))
            .children(add_panel)
    }
}

/// Las miniaturas por venir, con las medidas de `episode_card`.
fn episode_blocks() -> impl IntoElement {
    skeleton::zone("episodes-loading")
        .w_full()
        .flex()
        .gap_2()
        .overflow_hidden()
        .children((0..6).map(|_| {
            div()
                .w(rems(20.5))
                .flex_none()
                .p_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(skeleton::block().w_full().h(rems(11.25)))
                .child(skeleton::line(14., 1.5))
        }))
}

/// Nombre de la temporada según el proveedor, o «Temporada 3» si no tiene.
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

fn error_box(message: String) -> gpui::Div {
    div()
        .p_3()
        .rounded_md()
        .bg(theme::surface_2())
        .border_1()
        .border_color(theme::error())
        .flex()
        .flex_col()
        .items_start()
        .gap_3()
        .child(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::button::button;
    use application::{MetadataError, MetadataProvider};
    use domain::TitleDetails;
    use domain::TitleKind;
    use gpui::{TestAppContext, point, px};

    /// Proveedor que solo conoce las temporadas (o su fallo) y sus episodios.
    struct Seasons(Result<Vec<Season>, MetadataError>, fn(u16) -> Vec<Episode>);

    fn episode(season: u16, number: u16, aired: bool) -> Episode {
        Episode {
            season,
            number,
            name: format!("Episodio {number}"),
            runtime_minutes: None,
            thumbnail: None,
            aired,
        }
    }

    /// 40 episodios ya emitidos.
    fn forty(season: u16) -> Vec<Episode> {
        (1..=40).map(|n| episode(season, n, true)).collect()
    }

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
                    original_language: None,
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
            Ok((self.1)(season))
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
                button("activate", "Activar", theme::surface_2()),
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
        series_page_with(seasons, forty, None)
    }

    /// Como la abre el catálogo: con el progreso ya leído antes de que llegue la ficha.
    fn series_page_with(
        seasons: Result<Vec<Season>, MetadataError>,
        episodes: fn(u16) -> Vec<Episode>,
        progress: Option<(ManageProgress, ProfileId)>,
    ) -> impl FnOnce(&mut Window, &mut Context<SeriesPage>) -> SeriesPage {
        move |_, cx| {
            let torrents = cx.new(|_| TorrentPanel::new(Err("sin motor".into())));
            let title = Title {
                original_language: None,
                id: 1,
                kind: TitleKind::Series,
                name: "Serie de prueba".into(),
                year: None,
                synopsis: String::new(),
                poster: None,
            };
            let catalog = BrowseCatalog::new(Arc::new(Seasons(seasons, episodes)));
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
            series.update(cx, |series, _| series.track_progress(progress));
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
        cx.update(|window, cx| input::focus_for_test("series/seasons", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        // La lista se abre en la elegida y las flechas llegan a la otra.
        assert!(has_focus("series/season/1", cx));
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();

        assert_eq!(series.read_with(cx, |view, _| view.season), Some(2));
        assert!(has_focus("series/seasons", cx));
    }

    #[gpui::test]
    fn escape_closes_the_season_list_without_leaving_the_series(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1), season(2)])));
        cx.run_until_parked();
        cx.update(|window, cx| input::focus_for_test("series/seasons", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        cx.simulate_keystrokes("escape");
        cx.run_until_parked();

        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
        assert!(has_focus("series/seasons", cx));
        page.read_with(cx, |page, _| assert!(!page.went_back));
    }

    /// CA-56.2 y CA-56.5: la temporada actual se ve con el foco aunque quede lejos, y el clic en
    /// el velo cierra sin cambiarla.
    #[gpui::test]
    fn the_season_panel_shows_the_current_one_and_closes_from_the_scrim(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (page, cx) = cx.add_window_view(series_page(Ok((1..=40).map(season).collect())));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        series.update(cx, |view, cx| view.pick_season(40, cx));
        cx.run_until_parked();
        cx.update(|window, cx| input::focus_for_test("series/seasons", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert!(has_focus("series/season/40", cx));
        let list = cx.debug_bounds("seasons-list").expect("la lista");
        let current = cx.debug_bounds("season-40").expect("la actual");
        assert!(
            current.top() >= list.top() && current.bottom() <= list.bottom(),
            "{current:?} fuera de {list:?}"
        );

        cx.simulate_click(point(px(4.), px(200.)), gpui::Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
        assert!(has_focus("series/seasons", cx));
        assert_eq!(series.read_with(cx, |view, _| view.season), Some(40));
    }

    #[gpui::test]
    fn a_new_season_starts_its_episodes_at_the_top(cx: &mut TestAppContext) {
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1), season(2)])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        let scroll = series.read_with(cx, |view, _| view.episodes_scroll.clone());
        scroll.set_offset(point(-scroll.max_offset().x, px(0.)));
        assert!(scroll.offset().x < px(0.));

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
                    source: None,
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

    fn saved(season: u16, episode: u16, position: f64, at: i64) -> ProgressEntry {
        ProgressEntry {
            title: application::SavedTitle {
                kind: TitleKind::Series,
                id: 1,
                name: "Serie de prueba".into(),
                poster: None,
            },
            season: Some(season),
            episode: Some(episode),
            position_secs: position,
            duration_secs: Some(100.),
            updated_at_ms: at,
            watched: false,
            source: None,
        }
    }

    fn store(entries: Vec<ProgressEntry>) -> (ManageProgress, ProfileId) {
        use application::ProfileStore;
        let store =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let ana = store.insert("Ana").unwrap().id;
        let service = ManageProgress::new(store);
        for entry in &entries {
            service.save(ana, entry).unwrap();
        }
        (service, ana)
    }

    /// Reabre la serie con ese progreso guardado: temporada a la vista y botón principal.
    fn reopened(
        cx: &mut TestAppContext,
        seasons: Vec<Season>,
        episodes: fn(u16) -> Vec<Episode>,
        saved: Vec<ProgressEntry>,
    ) -> (Option<u16>, Option<(u16, u16, bool)>) {
        let progress = Some(store(saved));
        let (page, cx) = cx.add_window_view(series_page_with(Ok(seasons), episodes, progress));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        series.read_with(cx, |view, _| {
            let target = view.target().map(|(e, r)| (e.season, e.number, r));
            (view.season, target)
        })
    }

    /// Los especiales van primero, como los entrega TMDB.
    fn two_seasons() -> Vec<Season> {
        vec![season(0), season(1), season(2)]
    }

    #[gpui::test]
    fn reopening_continues_the_unfinished_episode_or_the_next_one(cx: &mut TestAppContext) {
        let mut open = |saved| reopened(cx, two_seasons(), forty, saved);
        // Sin progreso, la primera temporada regular.
        assert_eq!(open(vec![]), (Some(1), Some((1, 1, false))));
        // El último visto a medias, aunque haya otro a medias más antiguo.
        let half = vec![saved(1, 1, 10., 1), saved(2, 3, 40., 5)];
        assert_eq!(open(half), (Some(2), Some((2, 3, true))));
        // Terminado (>= 90 %) el último visto: el siguiente.
        let done = vec![saved(2, 3, 40., 5), saved(1, 2, 95., 9)];
        assert_eq!(open(done), (Some(1), Some((1, 3, true))));
        // Era el último de la temporada: el primero de la siguiente.
        let last = vec![saved(1, 40, 95., 1)];
        assert_eq!(open(last), (Some(2), Some((2, 1, true))));
    }

    /// CA-25.12: con dos episodios a medias se ofrece el de la tarjeta, no el último visto.
    #[gpui::test]
    fn the_episode_chosen_in_continue_watching_wins_over_the_last_seen(cx: &mut TestAppContext) {
        let half = vec![saved(1, 1, 10., 1), saved(2, 3, 40., 5)];
        let chosen = half[0].clone();
        let progress = Some(store(half));
        let (page, cx) = cx.add_window_view(|window, cx| {
            let page = series_page_with(Ok(two_seasons()), forty, progress)(window, cx);
            page.series.update(cx, |view, _| view.ask_for(&chosen));
            page
        });
        cx.run_until_parked();
        page.read_with(cx, |page, cx| {
            let view = page.series.read(cx);
            assert_eq!(view.season, Some(1));
            let (episode, resuming) = view.target().unwrap();
            assert_eq!((episode.season, episode.number, resuming), (1, 1, true));
        });
    }

    /// CA-25.14: que falle la ficha no quita poder seguir.
    #[gpui::test]
    fn an_unfinished_episode_can_be_resumed_without_the_sheet(cx: &mut TestAppContext) {
        let failure = MetadataError::Unavailable("sin red".into());
        let progress = Some(store(vec![saved(2, 3, 40., 5)]));
        let (page, cx) = cx.add_window_view(series_page_with(Err(failure), forty, progress));
        cx.run_until_parked();
        assert!(has_focus("series/play", cx));
        page.read_with(cx, |page, cx| {
            let (episode, resuming) = page.series.read(cx).target().unwrap();
            assert_eq!((episode.season, episode.number, resuming), (2, 3, true));
        });
    }

    #[gpui::test]
    fn reopening_a_finished_series_plays_the_first_regular_season(cx: &mut TestAppContext) {
        let finished = vec![saved(2, 40, 95., 1)];
        assert_eq!(
            reopened(cx, two_seasons(), forty, finished),
            (Some(1), Some((1, 1, false)))
        );
    }

    #[gpui::test]
    fn continue_never_offers_an_episode_that_is_not_listed_or_aired(cx: &mut TestAppContext) {
        // Temporada 1: dos emitidos y uno anunciado; la 2, solo anunciada.
        fn weekly(season: u16) -> Vec<Episode> {
            match season {
                1 => vec![
                    episode(1, 1, true),
                    episode(1, 2, true),
                    episode(1, 3, false),
                ],
                _ => vec![episode(season, 1, false)],
            }
        }
        let mut open = |saved| reopened(cx, two_seasons(), weekly, saved);
        // El siguiente aún no se emitió: no se ofrece ni se salta de temporada.
        let caught_up = vec![saved(1, 2, 95., 1)];
        assert_eq!(open(caught_up), (Some(1), Some((1, 1, false))));
        // A medias en uno que TMDB ya no lista.
        let gone = vec![saved(1, 9, 40., 1)];
        assert_eq!(open(gone), (Some(1), Some((1, 1, false))));
        // Terminada la 1 y la 2 sin emitir: vuelve a la primera regular.
        let ahead = vec![saved(1, 3, 95., 1)];
        assert_eq!(open(ahead), (Some(1), Some((1, 1, false))));
    }

    #[gpui::test]
    fn with_nothing_aired_the_focus_starts_on_back(cx: &mut TestAppContext) {
        fn announced(season: u16) -> Vec<Episode> {
            vec![episode(season, 1, false)]
        }
        let (_, cx) = cx.add_window_view(series_page_with(Ok(vec![season(1)]), announced, None));
        cx.run_until_parked();
        assert!(!cx.update(|_, cx| input::is_painted_for_test("series/play", cx)));
        assert!(has_focus("series/back", cx));
    }

    #[gpui::test]
    fn finishing_a_season_without_leaving_moves_on_to_the_next(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (service, ana) = store(vec![saved(1, 39, 95., 1)]);
        let progress = Some((service.clone(), ana));
        let (page, cx) = cx.add_window_view(series_page_with(Ok(two_seasons()), forty, progress));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        series.update_in(cx, |view, window, cx| {
            view.open_episode(episode(1, 40, true), window, cx);
        });
        service.save(ana, &saved(1, 40, 95., 2)).unwrap();
        let opened = series.read_with(cx, |view, _| view.episode.clone().unwrap());
        opened.update_in(cx, |view, window, cx| view.back(window, cx));
        cx.run_until_parked();
        series.read_with(cx, |view, _| {
            assert_eq!(view.season, Some(2));
            let target = view.target().map(|(e, r)| (e.season, e.number, r));
            assert_eq!(target, Some((2, 1, true)));
        });
    }

    /// HU-75: solo el que va justo antes, también al cambiar de temporada.
    #[gpui::test]
    fn an_episode_knows_the_source_of_the_one_right_before(cx: &mut TestAppContext) {
        let with = |season, number, source: &str| ProgressEntry {
            source: Some(source.into()),
            ..saved(season, number, 95., i64::from(number))
        };
        let progress = Some(store(vec![with(1, 2, "dos"), with(1, 40, "final")]));
        let (page, cx) = cx.add_window_view(series_page_with(Ok(two_seasons()), forty, progress));
        cx.run_until_parked();
        page.read_with(cx, |page, cx| {
            let before = |season, number| {
                (page.series.read(cx)).source_before(&episode(season, number, true))
            };
            assert_eq!(before(1, 3).as_deref(), Some("dos"));
            assert_eq!(before(1, 4), None);
            assert_eq!(before(1, 2), None);
            assert_eq!(before(2, 1).as_deref(), Some("final"));
        });
    }

    /// Deja la serie cargando episodios, como antes de que respondan, y con el foco de partida
    /// pendiente.
    fn still_loading(
        cx: &mut TestAppContext,
    ) -> (
        Entity<SeriesView>,
        Vec<Episode>,
        &mut gpui::VisualTestContext,
    ) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1)])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        let episodes = series.update(cx, |view, cx| {
            let ready = std::mem::replace(&mut view.episodes, Load::Loading);
            view.known.clear();
            input::reset(cx);
            cx.notify();
            match ready {
                Load::Ready(episodes) => episodes,
                _ => panic!("sin episodios"),
            }
        });
        cx.run_until_parked();
        (series, episodes, cx)
    }

    fn arrive(
        series: &Entity<SeriesView>,
        episodes: Vec<Episode>,
        cx: &mut gpui::VisualTestContext,
    ) {
        series.update(cx, |view, cx| {
            view.known.insert(1, episodes.clone());
            view.episodes = Load::Ready(episodes);
            cx.notify();
        });
        cx.run_until_parked();
    }

    fn has_focus(key: &str, cx: &mut gpui::VisualTestContext) -> bool {
        cx.update(|window, cx| input::is_focused(key, window, cx))
    }

    #[gpui::test]
    fn the_initial_focus_moves_to_the_main_button_when_it_is_ready(cx: &mut TestAppContext) {
        let (series, episodes, cx) = still_loading(cx);
        assert!(has_focus("series/back", cx));

        arrive(&series, episodes, cx);

        assert!(has_focus("series/play", cx));
    }

    #[gpui::test]
    fn a_focus_the_user_moved_is_not_taken_by_the_main_button(cx: &mut TestAppContext) {
        let (series, episodes, cx) = still_loading(cx);
        cx.simulate_keystrokes("up");
        assert!(has_focus("torrents/on", cx) || has_focus("activate", cx));

        arrive(&series, episodes, cx);

        assert!(!has_focus("series/play", cx));
    }

    #[gpui::test]
    fn continue_opens_that_episode_and_back_keeps_the_chosen_season(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1), season(2)])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        series.update(cx, |view, cx| {
            view.pick_season(2, cx);
            view.saved = vec![saved(2, 3, 40., 5)];
        });
        cx.run_until_parked();
        // Enter activa «Continuar» con el teclado o el mando.
        cx.update(|window, cx| input::focus_for_test("series/play", window, cx));
        cx.simulate_keystrokes("enter");
        let opened = series.read_with(cx, |view, _| view.episode.clone());
        assert!(opened.is_some());
        opened
            .unwrap()
            .update_in(cx, |view, window, cx| view.back(window, cx));
        cx.run_until_parked();
        series.read_with(cx, |view, _| {
            assert!(view.episode.is_none());
            assert_eq!(view.season, Some(2));
        });
    }

    #[gpui::test]
    fn closing_the_sources_returns_to_the_episode_that_opened_them(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1), season(2)])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        for chosen in [1, 2] {
            series.update(cx, |view, cx| view.pick_season(chosen, cx));
            cx.run_until_parked();
            cx.update(|window, cx| input::focus_for_test("series/episode/3", window, cx));
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
            assert!(has_focus("sources/close", cx));
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
            assert!(series.read_with(cx, |view, _| view.episode.is_none()));
            assert!(has_focus("series/episode/3", cx), "temporada {chosen}");
        }
    }

    /// CA-70.10: lo que se pulsa en la ficha tiene nodo, rol y nombre; y al cerrar las fuentes
    /// el lector de pantalla vuelve a oír el episodio.
    #[gpui::test]
    fn the_sheet_controls_are_announced(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1)])));
        cx.run_until_parked();
        cx.simulate_accessibility_activation();
        let series = page.read_with(cx, |page, _| page.series.clone());
        series.update(cx, |view, cx| {
            let mut details = view.detail.details().unwrap().clone();
            details.cast = vec![domain::CastMember {
                name: "Intérprete".into(),
                character: None,
                portrait: None,
            }];
            view.detail.set_for_test(details);
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, cx| input::focus_for_test("series/episode/0", window, cx));
        cx.run_until_parked();
        let (nodes, focused) = cx.update(|window, _| input::accessible_for_test(window));
        for expected in [
            "Button 1. Episodio 1",
            "Button Temporada 1",
            "Tab Episodios (elegido)",
            "Tab Reparto",
        ] {
            assert!(
                nodes.iter().any(|node| node == expected),
                "{expected}: {nodes:?}"
            );
        }
        assert_eq!(focused.as_deref(), Some("Button 1. Episodio 1"));

        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let (_, focused) = cx.update(|window, _| input::accessible_for_test(window));
        assert_eq!(focused.as_deref(), Some("Button 1. Episodio 1"));
    }

    #[gpui::test]
    fn tabs_and_sections_without_data_are_not_painted(cx: &mut TestAppContext) {
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1)])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        assert!(cx.debug_bounds("series-body").is_some());
        assert!(cx.debug_bounds("movie-cast").is_none());
        assert!(!cx.update(|_, cx| input::is_painted_for_test("series/tab/1", cx)));
        series.update(cx, |view, cx| {
            let mut details = view.detail.details().unwrap().clone();
            details.cast = vec![domain::CastMember {
                name: "Intérprete".into(),
                character: None,
                portrait: None,
            }];
            view.detail.set_for_test(details);
            view.tab = Tab::Cast;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.update(|_, cx| input::is_painted_for_test("series/tab/1", cx)));
        assert!(cx.debug_bounds("movie-cast").is_some());
        assert!(cx.debug_bounds("movie-more").is_none());
    }

    #[gpui::test]
    fn late_suggestions_add_their_tab_without_moving_the_episodes(cx: &mut TestAppContext) {
        let (page, cx) = cx.add_window_view(series_page(Ok(vec![season(1)])));
        cx.run_until_parked();
        let series = page.read_with(cx, |page, _| page.series.clone());
        series.update(cx, |view, cx| {
            view.detail.suggested = true;
            cx.notify();
        });
        cx.run_until_parked();
        let at = cx.update(|_, cx| input::center_for_test("series/episode/0", cx));
        series.update(cx, |view, cx| {
            let mut details = view.detail.details().unwrap().clone();
            details.recommendations = vec![view.series.clone()];
            view.detail.set_for_test(details);
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.update(|_, cx| input::is_painted_for_test("series/tab/1", cx)));
        assert_eq!(
            cx.update(|_, cx| input::center_for_test("series/episode/0", cx)),
            at
        );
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
            aired: true,
        };
        assert_eq!(episode_label(&episode), "4. Piloto");
    }
}
