//! Raíz de composición: elige los adaptadores concretos de cada puerto.

use application::{
    BrowseCatalog, ConnectionMonitor, DiscoverCatalog, ListStreams, ManageAddons, ManageProfiles,
    ManageSettings, Player, SearchProvider, Torrents,
};
use application::{ManageCollections, ManageLibrary, ManageProgress};
use infra_addons::{FallbackSubtitles, StremioAddons};
use infra_meta::TmdbClient;
use infra_player::MpvPlayer;
use infra_store::SqliteStore;
use infra_streaming::RqbitEngine;
use std::sync::Arc;

/// Servicios que arma la raíz de composición y que la interfaz reparte a sus vistas.
#[derive(Clone)]
pub struct Services {
    pub catalog: Result<BrowseCatalog, String>,
    /// Géneros y páginas de Películas y Series (HU-21).
    pub discover: Result<DiscoverCatalog, String>,
    /// Búsqueda de títulos (HU-22).
    pub search: Result<Arc<dyn SearchProvider>, String>,
    pub store: Result<StoreServices, String>,
    pub player: Result<Arc<dyn Player>, String>,
    pub torrents: Result<Torrents, String>,
}

/// Raíz de composición: elige los adaptadores concretos de cada puerto.
pub fn compose() -> (Services, Result<ManageLibrary, String>, OpenStore) {
    let metadata = TmdbClient::from_env().map(Arc::new).map_err(|error| {
        tracing::error!(%error, "TMDB sin configurar");
        error.to_string()
    });
    let catalog = metadata
        .clone()
        .map(|metadata| BrowseCatalog::new(metadata));
    let discover = metadata
        .clone()
        .map(|metadata| DiscoverCatalog::new(metadata));
    let search = metadata
        .clone()
        .map(|metadata| metadata as Arc<dyn SearchProvider>);
    let open_store: OpenStore = Arc::new(move || {
        let store = infra_store::default_database_path()
            .ok_or_else(|| "no se encontró el directorio de datos del usuario".to_owned())
            .and_then(|path| SqliteStore::open(&path).map_err(|error| error.to_string()))
            .map(Arc::new)
            .map_err(|error| {
                tracing::error!(%error, "no se pudo abrir el almacén local");
                format!("No se pudo abrir el almacén local: {error}")
            })?;
        let library = ManageLibrary::new(store.clone());
        let services = StoreServices {
            addons: ManageAddons::new(Arc::new(StremioAddons), store.clone()),
            profiles: ManageProfiles::new(store.clone()),
            progress: ManageProgress::new(store.clone()),
            collections: ManageCollections::new(store.clone()),
            settings: ManageSettings::new(store.clone()),
            streams: metadata.clone().map(|metadata| {
                let monitor = Arc::new(ConnectionMonitor::new(metadata.clone()));
                ListStreams::new(metadata, store, Arc::new(StremioAddons), monitor)
                    .with_fallback_subtitles(Arc::new(FallbackSubtitles::default()))
            }),
        };
        Ok((services, library))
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
    let (store, library) = match open_store() {
        Ok((store, library)) => (Ok(store), Ok(library)),
        Err(error) => (Err(error.clone()), Err(error)),
    };
    // El espacio para ver torrents se recuerda en el almacén, si abrió (HU-43).
    let torrents = torrents.map(|torrents| match &store {
        Ok(store) => torrents.remembering(store.settings.clone()),
        Err(_) => torrents,
    });
    let services = Services {
        catalog,
        discover,
        search,
        store,
        player,
        torrents,
    };
    (services, library, open_store)
}

#[derive(Clone)]
pub struct StoreServices {
    pub addons: ManageAddons,
    pub profiles: ManageProfiles,
    pub progress: ManageProgress,
    pub collections: ManageCollections,
    pub settings: ManageSettings,
    pub streams: Result<ListStreams, String>,
}

pub type OpenStore = Arc<dyn Fn() -> Result<(StoreServices, ManageLibrary), String> + Send + Sync>;

impl Services {
    pub fn profiles(&self) -> Result<ManageProfiles, String> {
        self.store
            .as_ref()
            .map(|store| store.profiles.clone())
            .map_err(Clone::clone)
    }
}
