//! Interfaz GPUI y raíz de composición. Sin lógica de negocio: solo pide datos a
//! `application` y los dibuja.

mod addons_panel;
mod movie_view;
mod series_view;
mod torrent_panel;

use addons_panel::AddonsPanel;
use application::{
    BrowseCatalog, Catalog, ConnectionMonitor, ListStreams, ManageAddons, MetadataError, Player,
    Torrents,
};
use domain::{Title, TitleKind};
use gpui::{
    App, Bounds, ClickEvent, Context, Entity, FontWeight, Image, ImageFormat, SharedString,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, img, prelude::*, px, rgb, size,
};
use infra_addons::StremioAddons;
use infra_meta::TmdbClient;
use infra_player::MpvPlayer;
use infra_store::SqliteStore;
use infra_streaming::RqbitEngine;
use movie_view::{Back, MovieView, Watch};
use series_view::SeriesView;
use std::collections::HashMap;
use std::sync::Arc;
use torrent_panel::TorrentPanel;

/// Aviso que piden los términos de TMDB (AD-19).
const TMDB_NOTICE: &str =
    "This product uses the TMDB API but is not endorsed or certified by TMDB.";

enum State {
    Loading,
    Failed(String),
    Ready(Catalog),
}

/// Servicios que arma la raíz de composición y que la interfaz reparte a sus vistas.
struct Services {
    catalog: Result<BrowseCatalog, String>,
    addons: Result<ManageAddons, String>,
    streams: Result<ListStreams, String>,
    player: Result<Arc<dyn Player>, String>,
    torrents: Result<Torrents, String>,
}

struct CatalogView {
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
enum Opened {
    Movie(Entity<MovieView>),
    Series(Entity<SeriesView>),
}

impl CatalogView {
    fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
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

    fn close(&mut self, cx: &mut Context<Self>) {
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
        let body = if titles.is_empty() {
            div()
                .child("No hay títulos para mostrar.")
                .into_any_element()
        } else {
            div()
                .id(id)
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
                        .map(|(i, t)| self.row(i, t, cx).into_any_element())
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
    fn row(&self, index: usize, title: &Title, cx: &mut Context<Self>) -> impl IntoElement {
        let poster = title.poster.as_ref().and_then(|url| self.posters.get(url));
        let picture = match poster {
            Some(image) => img(image.clone()).w(px(92.)).h(px(138.)).into_any_element(),
            None => div()
                .w(px(92.))
                .h(px(138.))
                .bg(rgb(0x2a2e37))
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
        div()
            .id((id, index))
            .flex()
            .flex_shrink_0()
            .gap_3()
            .p_2()
            .rounded_md()
            .bg(rgb(0x1e2128))
            .cursor_pointer()
            .hover(|row| row.bg(rgb(0x2a3040)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open(opened.clone(), window, cx);
            }))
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
                            .text_color(rgb(0xb8bcc6))
                            .line_clamp(5)
                            .child(SharedString::from(title.synopsis.clone())),
                    ),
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
                .bg(rgb(0x4a1d1d))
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
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0x14161a))
            .text_color(rgb(0xe8e8e8))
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
                    .text_color(rgb(0x9aa0ab))
                    .child("Metadatos e imágenes: TMDB (The Movie Database).")
                    .child(TMDB_NOTICE),
            )
    }
}

/// Raíz de composición: elige los adaptadores concretos de cada puerto.
fn compose() -> Services {
    let metadata = TmdbClient::from_env().map(Arc::new).map_err(|error| {
        tracing::error!(%error, "TMDB sin configurar");
        error.to_string()
    });
    let store = infra_store::default_database_path()
        .ok_or_else(|| "no se encontró el directorio de datos del usuario".to_owned())
        .and_then(|path| SqliteStore::open(&path).map_err(|error| error.to_string()))
        .map(Arc::new)
        .map_err(|error| {
            tracing::error!(%error, "no se pudo abrir el almacén de addons");
            format!("No se pudo abrir la lista de addons: {error}")
        });
    // Sin la biblioteca el resto de la aplicación sigue; el error sale al reproducir.
    let player = MpvPlayer::open_default()
        .map(|player| Arc::new(player) as Arc<dyn Player>)
        .map_err(|error| {
            tracing::warn!(%error, "el reproductor no está disponible");
            error.to_string()
        });
    // Carpeta solo del motor, que se borra al arrancar y al apagarlo (AD-34).
    let torrents = infra_store::default_database_path()
        .and_then(|db| db.parent().map(|dir| dir.join("torrents")))
        .map(|dir| Torrents::new(Arc::new(RqbitEngine::new(dir))))
        .ok_or_else(|| "no se encontró el directorio de datos del usuario".to_owned());
    Services {
        catalog: metadata
            .clone()
            .map(|metadata| BrowseCatalog::new(metadata)),
        addons: store
            .clone()
            .map(|store| ManageAddons::new(Arc::new(StremioAddons), store)),
        streams: metadata.and_then(|metadata| {
            store.map(|store| {
                let monitor = Arc::new(ConnectionMonitor::new(metadata.clone()));
                ListStreams::new(metadata, store, Arc::new(StremioAddons), monitor)
            })
        }),
        player,
        torrents,
    }
}

fn main() {
    // Máximo INFO: dependencias de red registran URIs en DEBUG, y la clave v3 va en la URL (AD-18).
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    // Una variable ya definida en el entorno gana sobre `.env`. Nunca se registra su contenido (AD-18).
    if let Err(error) = dotenvy::dotenv()
        && !error.not_found()
    {
        tracing::debug!("no se pudo leer .env");
    }
    let services = compose();

    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1100.), px(760.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("vttvBox".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let window = cx.open_window(options, |window, cx| {
            cx.new(|cx| CatalogView::new(services, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(error) = window.await {
                tracing::error!(%error, "no se pudo abrir la ventana");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
