//! Interfaz GPUI y raíz de composición. Sin lógica de negocio: solo pide datos a
//! `application` y los dibuja.

mod addons_panel;

use addons_panel::AddonsPanel;
use application::{BrowseCatalog, Catalog, ManageAddons, MetadataError};
use domain::Title;
use gpui::{
    App, Bounds, Context, Entity, FontWeight, Image, ImageFormat, SharedString, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, img, prelude::*, px, rgb, size,
};
use infra_addons::StremioAddons;
use infra_meta::TmdbClient;
use infra_store::SqliteStore;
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

struct CatalogView {
    service: Option<BrowseCatalog>,
    state: State,
    posters: HashMap<String, Arc<Image>>,
    addons: Entity<AddonsPanel>,
}

impl CatalogView {
    fn new(
        service: Result<BrowseCatalog, String>,
        addons: Result<ManageAddons, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let addons = cx.new(|cx| AddonsPanel::new(addons, window, cx));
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
        }
    }

    fn loaded(&mut self, result: Result<Catalog, MetadataError>, cx: &mut Context<Self>) {
        self.state = match result {
            Ok(catalog) => {
                self.load_posters(&catalog, cx);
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
                .children(titles.iter().map(|t| self.row(t)))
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

    fn row(&self, title: &Title) -> impl IntoElement {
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
        div()
            .flex()
            .flex_shrink_0()
            .gap_3()
            .p_2()
            .rounded_md()
            .bg(rgb(0x1e2128))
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
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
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
                .child(self.column("movies", "Películas", &catalog.movies))
                .child(self.column("series", "Series", &catalog.series))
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
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child("vttvBox"),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap_4()
                    .child(div().flex_1().min_w_0().min_h_0().child(body))
                    .child(self.addons.clone()),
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
    let service = TmdbClient::from_env()
        .map(|client| BrowseCatalog::new(Arc::new(client)))
        .map_err(|error| {
            tracing::error!(%error, "TMDB sin configurar");
            error.to_string()
        });
    let addons = infra_store::default_database_path()
        .ok_or_else(|| "no se encontró el directorio de datos del usuario".to_owned())
        .and_then(|path| SqliteStore::open(&path).map_err(|error| error.to_string()))
        .map(|store| ManageAddons::new(Arc::new(StremioAddons), Arc::new(store)))
        .map_err(|error| {
            tracing::error!(%error, "no se pudo abrir el almacén de addons");
            format!("No se pudo abrir la lista de addons: {error}")
        });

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
            cx.new(|cx| CatalogView::new(service, addons, window, cx))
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
