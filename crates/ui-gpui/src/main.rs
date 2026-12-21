//! Interfaz GPUI y raíz de composición. Sin lógica de negocio: solo pide datos a
//! `application` y los dibuja.

mod app;
mod compose;
mod input;
mod movie_view;
mod player;
mod screens;
mod series_view;
mod settings;
mod shell;
mod theme;
mod torrent_panel;
mod widgets;

use app::AppRoot;
use compose::compose;
use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};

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
    let (services, library, open_store) = compose();

    gpui_platform::application().run(move |cx: &mut App| {
        cx.bind_keys(input::actions::bindings());
        cx.bind_keys(player::controls::bindings());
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
        let window = cx.open_window(options, |_window, cx| {
            #[cfg(target_os = "windows")]
            input::gamepad::start(_window, cx);
            cx.new(|cx| AppRoot::new(services, library, open_store, cx))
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
