//! Pantalla principal: listas de películas y series, y la ficha abierta.

use crate::addons_panel::AddonsPanel;
use crate::compose::Services;
use crate::input::{self, Spot, actions::Back as BackAction};
use crate::movie_view::{Back, MovieView, Watch};
use crate::series_view::SeriesView;
use crate::theme;
use crate::torrent_panel::TorrentPanel;
use application::{BrowseCatalog, Catalog, ListStreams, MetadataError, Player};
use domain::{Title, TitleKind};
use gpui::{
    ClickEvent, Context, Entity, FontWeight, Image, ImageFormat, ScrollHandle, SharedString,
    Window, div, img, prelude::*, px,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Aviso que piden los términos de TMDB (AD-19).
const TMDB_NOTICE: &str =
    "This product uses the TMDB API but is not endorsed or certified by TMDB.";

enum State {
    Loading,
    Failed(String),
    Ready(Catalog),
}

pub struct CatalogView {
    service: Option<BrowseCatalog>,
    state: State,
    posters: HashMap<String, Arc<Image>>,
    addons: Entity<AddonsPanel>,
    streams: Result<ListStreams, String>,
    player: Result<Arc<dyn Player>, String>,
    torrents: Entity<TorrentPanel>,
    /// Película o serie abierta, que ocupa el lugar de las listas.
    opened: Option<Opened>,
}

/// Lo que ocupa el lugar de las listas al elegir un título.
#[derive(Clone)]
enum Opened {
    Movie(Entity<MovieView>),
    Series(Entity<SeriesView>),
}

impl CatalogView {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Services {
            catalog: service,
            addons,
            streams,
            player,
            torrents,
        } = services;
        let addons = cx.new(|cx| AddonsPanel::new(addons, window, cx));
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
        Self {
            service,
            state,
            posters: HashMap::new(),
            addons,
            streams,
            player,
            torrents,
            opened: None,
        }
    }

    /// Abre una película (HU-03) o una serie (HU-06) en lugar de las listas.
    fn open(&mut self, title: Title, window: &mut Window, cx: &mut Context<Self>) {
        input::open_screen(cx);
        let (streams, player) = (self.streams.clone(), self.player.clone());
        let torrents = self.torrents.clone();
        let opened = match title.kind {
            TitleKind::Movie => {
                let watch = Watch::Movie(title);
                let movie =
                    cx.new(|cx| MovieView::new(watch, streams, player, torrents, window, cx));
                cx.subscribe(&movie, |this, _, _: &Back, cx| this.close(cx))
                    .detach();
                Opened::Movie(movie)
            }
            TitleKind::Series => {
                // Las series solo se listan si hay catálogo, así que siempre hay servicio.
                let Some(catalog) = self.service.clone() else {
                    return;
                };
                let series =
                    cx.new(|cx| SeriesView::new(title, catalog, streams, player, torrents, cx));
                cx.subscribe(&series, |this, _, _: &Back, cx| this.close(cx))
                    .detach();
                Opened::Series(series)
            }
        };
        self.opened = Some(opened);
        cx.notify();
    }

    /// Escape cierra el diálogo superior o vuelve en la ficha activa por el mismo camino
    /// que su botón de volver, que detiene la reproducción.
    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match input::top_dialog(cx) {
            Some("addons") => self.addons.update(cx, |panel, cx| panel.decline(cx)),
            Some("torrents") => self.torrents.update(cx, |panel, cx| panel.reject(cx)),
            Some(_) => cx.propagate(),
            None => match self.opened.clone() {
                Some(Opened::Movie(movie)) => movie.update(cx, |view, cx| view.back(window, cx)),
                Some(Opened::Series(series)) => {
                    series.update(cx, |view, cx| view.back(window, cx));
                }
                None => cx.propagate(),
            },
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        input::close_screen(cx);
        self.opened = None;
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
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let scroll = input::scroll(id, cx);
        let body = if titles.is_empty() {
            div()
                .child("No hay títulos para mostrar.")
                .into_any_element()
        } else {
            div()
                .id(id)
                .track_scroll(&scroll)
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
                        .map(|(i, t)| self.row(i, t, &scroll, cx).into_any_element())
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
        let row = div()
            .id((id, index))
            .flex()
            .flex_shrink_0()
            .gap_3()
            .p_2()
            .rounded_md()
            .bg(theme::surface_color())
            .cursor_pointer()
            .hover(|row| row.bg(theme::surface_2()))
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

impl Render for CatalogView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.state {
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
                .child(self.column("movies", "Películas", &catalog.movies, cx))
                .child(self.column("series", "Series", &catalog.series, cx))
                .into_any_element(),
        };
        let page = div()
            .size_full()
            .on_action(cx.listener(|this, _: &BackAction, window, cx| this.back(window, cx)))
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(theme::bg())
            .text_color(theme::text())
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .child("vttvBox"),
                    )
                    .child(self.torrents.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap_4()
                    .children(match &self.opened {
                        Some(Opened::Movie(movie)) => {
                            vec![div().flex_1().min_w_0().min_h_0().child(movie.clone())]
                        }
                        Some(Opened::Series(series)) => {
                            vec![div().flex_1().min_w_0().min_h_0().child(series.clone())]
                        }
                        None => vec![
                            div().flex_1().min_w_0().min_h_0().child(body),
                            div().child(self.addons.clone()),
                        ],
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::text_secondary())
                    .child("Metadatos e imágenes: TMDB (The Movie Database).")
                    .child(TMDB_NOTICE),
            );
        input::root(page, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    fn catalog(window: &mut Window, cx: &mut Context<CatalogView>) -> CatalogView {
        let services = Services {
            catalog: Err("sin catálogo".into()),
            addons: Err("sin almacén".into()),
            streams: Err("sin fuentes".into()),
            player: Err("sin reproductor".into()),
            torrents: Err("sin motor".into()),
        };
        let mut view = CatalogView::new(services, window, cx);
        view.state = State::Ready(Catalog {
            movies: vec![Title {
                id: 1,
                kind: TitleKind::Movie,
                name: "Película de prueba".into(),
                year: None,
                synopsis: String::new(),
                poster: None,
            }],
            series: Vec::new(),
        });
        view
    }

    #[gpui::test]
    fn enter_on_a_catalog_row_opens_its_movie(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog);
        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));

        cx.simulate_keystrokes("enter");

        assert!(catalog.read_with(cx, |view, _| matches!(view.opened, Some(Opened::Movie(_)))));
    }

    #[gpui::test]
    fn escape_closes_only_the_top_dialog(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog);
        cx.update(|window, cx| input::focus_for_test("addons/field", window, cx));
        cx.simulate_keystrokes("x enter");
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
}
