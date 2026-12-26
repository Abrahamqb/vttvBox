//! Interfaz GPUI y raíz de composición. Sin lógica de negocio: solo pide datos a
//! `application` y los dibuja.

mod app;
mod compose;
mod input;
mod messages;
mod movie_view;
/// Reproductor en pantalla: controles, pistas, carga y paso al episodio siguiente.
mod player;
mod screens;
mod settings;
mod shell;
mod system;
mod theme;
mod torrent_panel;
#[cfg(target_os = "windows")]
mod video_window;
mod widgets;

use app::AppRoot;
use compose::compose;
use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::fmt;
use tracing_subscriber::layer::{Layer, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;

/// El registro de la aplicación. Máximo INFO: dependencias de red registran URIs en DEBUG, y la
/// clave v3 va en la URL (AD-18). No lee `RUST_LOG`. Nada de `librqbit`: anota nombres de
/// torrents y archivos, y URL de rastreadores que a veces llevan clave (AGENTS.md §3).
fn log_to<W>(writer: W) -> impl tracing::Subscriber + Send + Sync
where
    W: for<'a> fmt::MakeWriter<'a> + Send + Sync + 'static,
{
    let ours = filter_fn(|meta| {
        *meta.level() <= tracing::Level::INFO && !meta.target().starts_with("librqbit")
    });
    tracing_subscriber::registry().with(fmt::layer().with_writer(writer).with_filter(ours))
}

fn main() {
    log_to(std::io::stdout).init();
    // Una variable ya definida en el entorno gana sobre `.env`. Nunca se registra su contenido (AD-18).
    if let Err(error) = dotenvy::dotenv()
        && !error.not_found()
    {
        tracing::debug!("no se pudo leer .env");
    }
    let (services, library, open_store) = compose();

    gpui_platform::application().run(move |cx: &mut App| {
        if let Err(error) = cx.text_system().add_fonts(theme::font_files()) {
            tracing::warn!(%error, "no se pudo cargar la tipografía; se usa la del sistema");
        }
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
            #[cfg(target_os = "linux")]
            icon: image::load_from_memory(include_bytes!(
                "../../../assets/icons/mango/original/redondo/256.png"
            ))
            .inspect_err(|error| tracing::warn!(%error, "no se pudo cargar el icono"))
            .ok()
            .map(|image| image.into_rgba8().into()),
            // Desde aquí cabe la interfaz en los dos modos (CA-57.2).
            window_min_size: Some(size(px(960.), px(600.))),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("vttvBox".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let window = cx.open_window(options, |_window, cx| {
            #[cfg(target_os = "windows")]
            {
                input::gamepad::start(_window, cx);
                video_window::attach(_window);
            }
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

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn torrent_names_and_tracker_addresses_never_reach_the_log() {
        let buffer = Buffer::default();
        let writer = buffer.clone();
        tracing::subscriber::with_default(super::log_to(move || writer.clone()), || {
            tracing::info!(target: "librqbit::session", name = "Nombre.Privado", "added torrent");
            tracing::error!(target: "librqbit_tracker_comms", url = "clave-privada", "fallo");
            let span = tracing::info_span!(target: "librqbit", "rastreador", url = "clave-en-span");
            let _inside = span.enter();
            tracing::debug!(uri = "clave-en-debug", "petición");
            tracing::info!("aviso propio");
        });
        let log = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
        assert!(log.contains("aviso propio"), "{log}");
        for secret in ["Nombre.Privado", "clave"] {
            assert!(!log.contains(secret), "{log}");
        }
    }
}
