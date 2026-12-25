//! Raíz de composición: elige los adaptadores concretos de cada puerto.

use application::{
    AddonStore, CatalogProvider, ImageSpace, LanguageMemory, LinkProbe, MetadataProvider,
    MetadataSource, MetadataStore,
};
use application::{
    BrowseCatalog, ConnectionMonitor, DiscoverCatalog, ListStreams, ManageAddons, ManageProfiles,
    ManageSettings, ManageStorage, Player, PlayerError, SearchProvider, Torrents, VideoPath,
};
use application::{ManageCollections, ManageLibrary, ManageProgress};
use infra_addons::{FallbackSubtitles, StremioAddons};
use infra_meta::{CinemetaClient, ConfigError, IntroDbClient, TmdbClient, WikimediaClient};
use infra_player::MpvPlayer;
use infra_store::{DiskHome, DiskImages, DiskPlaces, JsonAddons, Locations, SqliteStore};
use infra_streaming::RqbitEngine;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// Servicios que arma la raíz de composición y que la interfaz reparte a sus vistas.
#[derive(Clone)]
pub struct Services {
    /// Listas, fichas e imágenes.
    pub catalog: Result<BrowseCatalog, String>,
    /// Géneros y páginas de Películas y Series (HU-21).
    pub discover: Result<DiscoverCatalog, String>,
    /// Búsqueda de títulos (HU-22).
    pub search: Result<Arc<dyn SearchProvider>, String>,
    /// Todo lo que se guarda en el dispositivo.
    pub store: Result<StoreServices, String>,
    /// Reproductor.
    pub player: Result<Arc<dyn Player>, String>,
    /// Motor de torrents.
    pub torrents: Result<Torrents, String>,
}

/// Raíz de composición: elige los adaptadores concretos de cada puerto.
pub fn compose() -> (Services, Result<ManageLibrary, String>, OpenStore) {
    let locations = Locations::detect();
    // Antes de abrir nada: aquí se termina un cambio de carpeta pedido la vez anterior (AD-142).
    let session = locations.prepare();
    // La que elige la persona se lee de sus datos; sin ellos vale la predeterminada.
    let torrents_dir = Arc::new(Mutex::new(
        session.as_ref().map(infra_store::Session::default_torrents),
    ));
    let chosen_dir = torrents_dir.clone();
    let open_store: OpenStore = Arc::new(move || {
        let session = session
            .clone()
            .ok_or_else(|| crate::messages::STORE.to_owned())?;
        let store = SqliteStore::open(&session.database())
            .map(Arc::new)
            .map_err(|error| {
                tracing::error!(%error, "no se pudo abrir el almacén local");
                crate::messages::store(&error).to_owned()
            })?;
        let library = ManageLibrary::new(store.clone());
        let settings = ManageSettings::new(store.clone());
        let places = DiskPlaces::new(locations.clone(), session.clone(), store.clone());
        // Vacía cuando el motor ya existe: al reintentar no se borra una carpeta en uso.
        let mut dir = chosen_dir.lock().unwrap_or_else(PoisonError::into_inner);
        if dir.is_some() {
            places.drop_old_torrents();
            *dir = Some(places.torrents());
        }
        drop(dir);
        let images = ImageSpace::new(Arc::new(DiskImages::new(places.images())), settings.clone());
        let services = StoreServices {
            addons: ManageAddons::new(Arc::new(StremioAddons), store.clone())
                .with_file(Arc::new(JsonAddons)),
            profiles: ManageProfiles::new(store.clone()),
            progress: ManageProgress::new(store.clone()),
            collections: ManageCollections::new(store.clone()),
            settings,
            languages: store.clone(),
            storage: Some(ManageStorage::new(Arc::new(places), images.clone())),
            setup: Some(
                ProviderSetup::new(store.clone(), store)
                    .with_images(images)
                    .with_homes(session.homes()),
            ),
            streams: Err(crate::messages::TITLES.into()),
        };
        Ok((services, library))
    });
    let (store, library) = match open_store() {
        Ok((store, library)) => (Ok(store), Ok(library)),
        Err(error) => (Err(error.clone()), Err(error)),
    };
    // Cambiarla exige reiniciar (AD-157). Sin poder leerla vale la predeterminada.
    let path = (store.as_ref().ok()).and_then(|store| store.settings.video_path().ok());
    // Sin la biblioteca el resto de la aplicación sigue; el error sale al reproducir.
    let player = open_player(path.unwrap_or_default())
        .map(|player| Arc::new(player) as Arc<dyn Player>)
        .map_err(|error| {
            tracing::warn!(%error, "el reproductor no está disponible");
            crate::messages::player_start(&error).into()
        });
    // Carpeta solo del motor, que se borra al arrancar y al apagarlo (AD-34).
    let torrents = torrents_dir
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .map(|dir| Torrents::new(Arc::new(RqbitEngine::new(dir))))
        .ok_or_else(|| "El motor de torrents no está disponible.".to_owned());
    // El espacio para ver torrents se recuerda en el almacén, si abrió (HU-43).
    let torrents = torrents.map(|torrents| match &store {
        Ok(store) => torrents
            .remembering(store.settings.clone())
            .with_memory(store.languages.clone()),
        Err(_) => torrents,
    });
    let services = Services {
        catalog: Err(crate::messages::TITLES.into()),
        discover: Err(crate::messages::TITLES.into()),
        search: Err(crate::messages::TITLES.into()),
        store,
        player,
        torrents,
    };
    (services, library, open_store)
}

/// En Windows la tarjeta gráfica pone el vídeo debajo de la interfaz sin pasar por la CPU (AD-157).
#[cfg(target_os = "windows")]
fn open_player(path: VideoPath) -> Result<MpvPlayer, PlayerError> {
    use crate::video_window;
    use infra_player::Screen;
    // Con esta variable GPUI no compone, y no habría dónde poner el vídeo.
    let flat =
        std::env::var("GPUI_DISABLE_DIRECT_COMPOSITION").is_ok_and(|v| v == "true" || v == "1");
    let screen = match path {
        _ if flat => None,
        VideoPath::Automatic | VideoPath::Composed => Some(Screen::Composed(Box::new(|chain| {
            // SAFETY: `infra-player` entrega nulo o el `IDXGISwapChain` de mpv, vivo durante la
            // llamada.
            unsafe { gpui_renderer_d3d11::set_video_chain(chain) };
        }))),
        VideoPath::Window => video_window::create().map(|window| {
            Screen::Window(
                window,
                Box::new(|chain| video_window::show(!chain.is_null())),
            )
        }),
        VideoPath::Compatible => None,
    };
    screen.map_or_else(MpvPlayer::open_default, MpvPlayer::open_on_gpu)
}

/// La vía compatible, hasta que este sistema tenga la suya (HU-118).
#[cfg(not(target_os = "windows"))]
fn open_player(_: VideoPath) -> Result<MpvPlayer, PlayerError> {
    MpvPlayer::open_default()
}

/// Casos de uso que dependen de la base de datos.
#[derive(Clone)]
pub struct StoreServices {
    /// Cómo construir el proveedor de metadatos; `None` si no se puede cambiar.
    pub setup: Option<ProviderSetup>,
    /// Addons instalados.
    pub addons: ManageAddons,
    /// Perfiles.
    pub profiles: ManageProfiles,
    /// Progreso e historial.
    pub progress: ManageProgress,
    /// Colecciones.
    pub collections: ManageCollections,
    /// Preferencias del dispositivo.
    pub settings: ManageSettings,
    /// Carpetas de la aplicación; `None` en las pruebas que no las usan.
    pub storage: Option<ManageStorage>,
    /// Idiomas ya comprobados de cada fuente.
    pub languages: Arc<dyn LanguageMemory>,
    /// Fuentes de un título.
    pub streams: Result<ListStreams, String>,
}

/// Abre la base de datos. Se guarda para poder reintentarlo.
pub type OpenStore = Arc<dyn Fn() -> Result<(StoreServices, ManageLibrary), String> + Send + Sync>;

impl Services {
    /// Los perfiles, o por qué no se pudieron abrir los datos.
    pub fn profiles(&self) -> Result<ManageProfiles, String> {
        self.store
            .as_ref()
            .map(|store| store.profiles.clone())
            .map_err(Clone::clone)
    }
}

/// Nombre con que se guarda la clave de TMDB en el almacén de credenciales del sistema.
pub const CREDENTIAL: &str = "vttvBox/metadata/tmdb";

/// Lo necesario para construir los servicios de un proveedor de metadatos.
#[derive(Clone)]
pub struct ProviderSetup {
    db: Arc<dyn MetadataStore>,
    addons: Arc<dyn AddonStore>,
    /// Imágenes guardadas; `None` si no se guardan.
    pub images: Option<ImageSpace>,
    /// Base de datos, junto a la que se guarda el último Inicio de cada proveedor.
    homes: Option<PathBuf>,
    /// Las pruebas lo apuntan a un servidor falso.
    pub(crate) tmdb_api: String,
    /// Si `TMDB_API_KEY` trae una clave. Las pruebas lo fijan para no depender del equipo.
    pub(crate) env_key: bool,
}

/// Casos de uso que dependen del proveedor de metadatos elegido.
#[derive(Clone)]
pub struct ProviderServices {
    /// Proveedor con el que se construyeron.
    pub source: MetadataSource,
    catalog: BrowseCatalog,
    discover: DiscoverCatalog,
    search: Arc<dyn SearchProvider>,
    streams: ListStreams,
}

impl ProviderSetup {
    /// Sin guardar imágenes ni el último Inicio.
    pub fn new(db: Arc<dyn MetadataStore>, addons: Arc<dyn AddonStore>) -> Self {
        Self {
            db,
            addons,
            images: None,
            homes: None,
            tmdb_api: infra_meta::API_BASE.into(),
            env_key: !matches!(TmdbClient::from_env(), Err(ConfigError::MissingKey)),
        }
    }

    /// Guarda y reutiliza las imágenes.
    pub fn with_images(mut self, images: ImageSpace) -> Self {
        self.images = Some(images);
        self
    }

    /// Guarda el último Inicio de cada proveedor en la carpeta `dir`.
    pub fn with_homes(mut self, dir: PathBuf) -> Self {
        self.homes = Some(dir);
        self
    }

    /// Proveedor elegido, o el inicial si no se puede leer.
    pub fn source(&self) -> MetadataSource {
        self.db.source().unwrap_or_default()
    }

    /// Guarda el proveedor elegido. El error es el texto para la persona.
    pub fn save(&self, source: MetadataSource) -> Result<(), &'static str> {
        self.db
            .select(source)
            .map_err(|_| "No se pudo guardar tu elección en este dispositivo.")
    }

    /// Construye los servicios de `source`. Con `validate` comprueba antes la clave. El error es el
    /// texto para la persona.
    pub fn build(
        &self,
        source: MetadataSource,
        key: Option<&str>,
        validate: bool,
    ) -> Result<ProviderServices, &'static str> {
        match source {
            MetadataSource::Cinemeta => {
                let client =
                    CinemetaClient::new(self.db.clone()).map_err(|e| config_message(&e))?;
                let client = Arc::new(client);
                let mut services = self.bundle(source, client.clone());
                // Solo aquí: la ficha de TMDB ya trae fotos y recomendaciones, y con TMDB no se
                // consulta a Wikimedia (AD-82, AD-83).
                let photos = WikimediaClient::new().map_err(|e| config_message(&e))?;
                services.catalog = services
                    .catalog
                    .with_related(client)
                    .with_portraits(Arc::new(photos));
                Ok(services)
            }
            MetadataSource::Tmdb => {
                let client = match key {
                    Some(key) => TmdbClient::new(&self.tmdb_api, infra_meta::IMAGE_BASE, key),
                    None => TmdbClient::from_env(),
                }
                .map_err(|e| match e {
                    ConfigError::MissingKey if validate => crate::messages::NO_KEY,
                    e => config_message(&e),
                })?;
                if validate {
                    client
                        .validate()
                        .map_err(|e| crate::messages::key_check(&e))?;
                }
                Ok(self.bundle(source, Arc::new(client)))
            }
        }
    }

    /// Reúne los casos de uso sobre un mismo cliente.
    pub(crate) fn bundle<T>(&self, source: MetadataSource, client: Arc<T>) -> ProviderServices
    where
        T: MetadataProvider + CatalogProvider + SearchProvider + LinkProbe + 'static,
    {
        let monitor = Arc::new(ConnectionMonitor::new(client.clone()));
        let mut catalog = BrowseCatalog::new(client.clone());
        if let Some(images) = &self.images {
            catalog = catalog.with_images(images.cache());
        }
        if let Some(dir) = &self.homes {
            let file = match source {
                MetadataSource::Cinemeta => "home-cinemeta.json",
                MetadataSource::Tmdb => "home-tmdb.json",
            };
            catalog = catalog.with_home(Arc::new(DiskHome::new(dir.join(file))));
        }
        let mut streams = ListStreams::new(
            client.clone(),
            self.addons.clone(),
            Arc::new(StremioAddons),
            monitor,
        )
        .with_fallback_subtitles(Arc::new(FallbackSubtitles::default()));
        // Sin él todo lo demás sigue: solo falta el botón (AD-145).
        match IntroDbClient::new() {
            Ok(intros) => streams = streams.with_intros(Arc::new(intros)),
            Err(error) => tracing::warn!(%error, "TheIntroDB no está disponible"),
        }
        ProviderServices {
            source,
            catalog,
            discover: DiscoverCatalog::new(client.clone())
                .with_addons(self.addons.clone(), Arc::new(StremioAddons)),
            search: client,
            streams,
        }
    }
}

impl Services {
    /// Sustituye los servicios que dependen del proveedor.
    pub fn install(&mut self, provider: Result<ProviderServices, &'static str>) {
        let provider = provider.map_err(str::to_owned);
        self.catalog = provider.clone().map(|p| p.catalog);
        self.discover = provider.clone().map(|p| p.discover);
        self.search = provider.clone().map(|p| p.search);
        if let Ok(store) = &mut self.store {
            store.streams = provider.map(|p| p.streams);
        }
    }
}

/// Mensaje para un adaptador de metadatos que no se pudo crear.
fn config_message(error: &ConfigError) -> &'static str {
    match error {
        ConfigError::MissingKey => crate::messages::TMDB,
        ConfigError::Client(_) => crate::messages::TITLES,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cinemeta_sheets_get_photos_and_suggestions_from_outside_the_provider() {
        let store = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let setup = ProviderSetup::new(store.clone(), store);
        let build = |source, key| setup.build(source, key, false).unwrap().catalog;
        let cinemeta = build(MetadataSource::Cinemeta, None);
        assert!(cinemeta.suggests_related() && cinemeta.shows_portraits());
        let tmdb = build(MetadataSource::Tmdb, Some("clave-falsa"));
        assert!(!tmdb.suggests_related() && !tmdb.shows_portraits());
    }

    #[test]
    fn each_provider_keeps_its_own_last_home() {
        let dir = std::env::temp_dir().join(format!("vttvbox-homes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let setup = ProviderSetup::new(store.clone(), store).with_homes(dir.clone());
        let build = |source, key| setup.build(source, key, false).unwrap().catalog;
        let sources = [
            (MetadataSource::Cinemeta, None, "Cinemeta"),
            (MetadataSource::Tmdb, Some("clave-falsa"), "TMDB"),
        ];
        for (source, key, name) in sources {
            let title = domain::Title {
                id: 1,
                kind: domain::TitleKind::Movie,
                name: name.into(),
                year: Some(2026),
                synopsis: "Sinopsis".into(),
                poster: Some("cartel".into()),
                original_language: None,
            };
            let popular = application::Catalog {
                movies: vec![title],
                series: Vec::new(),
            };
            let art = Vec::new();
            build(source, key).save_home(&application::SavedHome { popular, art });
        }
        // Otra construcción, como al volver a abrir el programa.
        for (source, key, name) in sources {
            let (home, _) = build(source, key).saved_home().expect(name);
            assert_eq!(home.featured[0].name, name);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
