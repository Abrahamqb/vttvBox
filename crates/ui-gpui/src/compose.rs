//! Raíz de composición: elige los adaptadores concretos de cada puerto.

use application::{
    BrowseCatalog, ConnectionMonitor, ListStreams, ManageAddons, ManageProfiles, Player, Torrents,
};
use infra_addons::StremioAddons;
use infra_meta::TmdbClient;
use infra_player::MpvPlayer;
use infra_store::SqliteStore;
use infra_streaming::RqbitEngine;
use std::sync::Arc;

/// Servicios que arma la raíz de composición y que la interfaz reparte a sus vistas.
#[derive(Clone)]
pub struct Services {
    pub catalog: Result<BrowseCatalog, String>,
    pub addons: Result<ManageAddons, String>,
    pub profiles: Result<ManageProfiles, String>,
    pub streams: Result<ListStreams, String>,
    pub player: Result<Arc<dyn Player>, String>,
    pub torrents: Result<Torrents, String>,
}

/// Raíz de composición: elige los adaptadores concretos de cada puerto.
pub fn compose() -> Services {
    let metadata = TmdbClient::from_env().map(Arc::new).map_err(|error| {
        tracing::error!(%error, "TMDB sin configurar");
        error.to_string()
    });
    let store = infra_store::default_database_path()
        .ok_or_else(|| "no se encontró el directorio de datos del usuario".to_owned())
        .and_then(|path| SqliteStore::open(&path).map_err(|error| error.to_string()))
        .map(Arc::new)
        .map_err(|error| {
            tracing::error!(%error, "no se pudo abrir el almacén local");
            format!("No se pudo abrir el almacén local: {error}")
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
        profiles: store.clone().map(|store| ManageProfiles::new(store)),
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
