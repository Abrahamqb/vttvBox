//! Raíz de la ventana: elige entre el selector de perfiles y el catálogo del perfil activo,
//! que vive solo en memoria (AD-49, AD-51).

use crate::compose::{OpenStore, Services};
use crate::input;
use crate::player::monitor::Monitor;
use crate::screens::catalog::{CatalogView, SwitchProfile};
use crate::screens::library::{
    ActiveLibrary, Languages, LibrarySession, SkipIntros, TestCount, TestSources,
};
use crate::screens::profiles::{Chosen, LanguagesChosen, ProfilesView, RetryStore};
use crate::settings::video::VideoChoice;
use crate::widgets::avatar::LiveAvatar;
use application::{DEFAULT_TEST_COUNT, ManageLibrary, SourcePrefs};
use domain::{Profile, ProfileId};
use gpui::{Context, Entity, Window, div, prelude::*};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Raíz de la ventana: elige entre la pantalla de perfiles y la aplicación de un perfil.
pub struct AppRoot {
    services: Services,
    library: Result<ManageLibrary, String>,
    profiles: Entity<ProfilesView>,
    /// Catálogo del perfil elegido; sin él se muestra el selector.
    catalog: Option<Entity<CatalogView>>,
}

impl AppRoot {
    /// Muestra los perfiles. `open_store` vuelve a abrir los datos si fallaron al arrancar.
    pub fn new(
        services: Services,
        library: Result<ManageLibrary, String>,
        open_store: OpenStore,
        cx: &mut Context<Self>,
    ) -> Self {
        let profiles = cx.new(|cx| ProfilesView::new(services.profiles(), cx));
        cx.subscribe(&profiles, |this, _, Chosen(profile): &Chosen, cx| {
            this.choose(profile.clone(), cx);
        })
        .detach();
        cx.subscribe(&profiles, |this, _, &LanguagesChosen(profile), _| {
            this.languages_chosen(profile);
        })
        .detach();
        cx.subscribe(&profiles, move |_, _, _: &RetryStore, cx| {
            let open_store = open_store.clone();
            cx.spawn(async move |this, cx| {
                let store = cx
                    .background_executor()
                    .spawn(async move { open_store() })
                    .await;
                this.update(cx, |root, cx| {
                    (root.services.store, root.library) = match store {
                        Ok((store, library)) => (Ok(store), Ok(library)),
                        Err(error) => (Err(error.clone()), Err(error)),
                    };
                    let service = root.services.profiles();
                    root.profiles
                        .update(cx, |view, cx| view.set_service(service, cx));
                })
                .ok();
            })
            .detach();
        })
        .detach();
        Self {
            services,
            library,
            profiles,
            catalog: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn catalog_for_test(&self) -> Option<&Entity<CatalogView>> {
        self.catalog.as_ref()
    }

    /// Antes de entrar por primera vez, a quien no eligió idioma se le pregunta (CA-66.7).
    fn choose(&mut self, profile: Profile, cx: &mut Context<Self>) {
        let ask = Languages::on(cx)
            && self.services.store.as_ref().is_ok_and(|store| {
                (store.settings.never_chose(&profile))
                    .inspect_err(|error| tracing::warn!(%error, "no se pudo leer la preferencia"))
                    .unwrap_or(false)
            });
        if ask {
            self.profiles.update(cx, |view, cx| view.ask(profile, cx));
        } else {
            self.enter(profile, cx);
        }
    }

    /// Anota que ya eligió, sin tocar la pestaña que tuviera.
    fn languages_chosen(&self, profile: ProfileId) {
        let Ok(store) = &self.services.store else {
            return;
        };
        let settings = &store.settings;
        let saved = settings
            .source_prefs(profile)
            .and_then(|saved| match saved {
                Some(_) => Ok(()),
                None => settings.set_source_prefs(profile, SourcePrefs::default()),
            });
        if let Err(error) = saved {
            tracing::warn!(%error, "no se pudo anotar que ya eligió idioma");
        }
    }

    fn enter(&mut self, profile: Profile, cx: &mut Context<Self>) {
        let Some(setup) = self
            .services
            .store
            .as_ref()
            .ok()
            .and_then(|s| s.setup.clone())
        else {
            self.show_catalog(profile, cx);
            return;
        };
        let source = setup.source();
        if source == application::MetadataSource::Cinemeta {
            self.services.install(setup.build(source, None, false));
            self.show_catalog(profile, cx);
            return;
        }
        let credentials = cx.read_credentials(crate::compose::CREDENTIAL);
        cx.spawn(async move |this, cx| {
            let (key, vault_failed) = match credentials.await {
                Ok(saved) => (
                    saved.and_then(|(_, bytes)| String::from_utf8(bytes).ok()),
                    false,
                ),
                Err(_) => (None, true),
            };
            this.update(cx, |this, cx| {
                // Sin almacén todavía puede valer la clave del entorno.
                let provider =
                    setup.build(source, key.as_deref(), false).map_err(
                        |error| match vault_failed {
                            true => crate::messages::VAULT,
                            false => error,
                        },
                    );
                this.services.install(provider);
                this.show_catalog(profile, cx);
            })
            .ok();
        })
        .detach();
    }

    fn show_catalog(&mut self, profile: Profile, cx: &mut Context<Self>) {
        input::reset(cx);
        cx.set_global(ActiveLibrary(Some(LibrarySession {
            profile: profile.id,
            preferences: profile.preferences,
            service: self.library.clone(),
            collections: self
                .services
                .store
                .as_ref()
                .map(|store| store.collections.clone())
                .map_err(Clone::clone),
            catalog: self.services.catalog.as_ref().ok().cloned(),
            settings: self
                .services
                .store
                .as_ref()
                .ok()
                .map(|store| store.settings.clone()),
        })));
        let catalog = cx.new(|cx| CatalogView::new(self.services.clone(), profile.clone(), cx));
        cx.subscribe(
            &catalog.read(cx).metadata.clone(),
            move |this, _, provider: &crate::compose::ProviderServices, cx| {
                // La vista nueva no conserva respuestas del proveedor anterior, pero sí el
                // lugar en el que está la persona.
                let place = this.catalog.as_ref().map(|view| view.read(cx).place());
                this.services.install(Ok(provider.clone()));
                this.show_catalog(profile.clone(), cx);
                if let (Some(place), Some(view)) = (place, &this.catalog) {
                    view.update(cx, |view, cx| view.restore(place, cx));
                    // El control pulsado puede no existir ya: el foco vuelve a su sección.
                    if place.0 == crate::shell::Destination::Settings {
                        input::refocus("settings/metadata", cx);
                    }
                }
            },
        )
        .detach();
        cx.subscribe(&catalog, |this, _, _: &SwitchProfile, cx| this.leave(cx))
            .detach();
        self.catalog = Some(catalog);
        cx.notify();
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        if let Ok(player) = &self.services.player {
            player.stop();
        }
        input::reset(cx);
        self.catalog = None;
        cx.set_global(ActiveLibrary(None));
        self.profiles.update(cx, ProfilesView::show);
        cx.notify();
    }
}

/// Con `VTTVBOX_TEST_FRAMES` definida, anota cada segundo cuántas veces se dibujó la ventana, para
/// `scripts/medir.py` (HU-110). Sin dibujo no anota nada.
fn count_frame() {
    static ON: LazyLock<bool> = LazyLock::new(|| std::env::var_os("VTTVBOX_TEST_FRAMES").is_some());
    static COUNT: Mutex<Option<(Instant, u32)>> = Mutex::new(None);
    if !*ON {
        return;
    }
    let Ok(mut count) = COUNT.lock() else { return };
    let (since, frames) = count.get_or_insert_with(|| (Instant::now(), 0));
    *frames += 1;
    if since.elapsed() >= Duration::from_secs(1) {
        tracing::info!(frames = *frames, "fotogramas");
        *count = None;
    }
}

impl Render for AppRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        count_frame();
        // El selector de perfiles mide como el resto en el modo guardado (CA-57.11); el catálogo
        // fija el suyo.
        if self.catalog.is_none() {
            let saved = (self.services.store.as_ref().ok())
                .and_then(|store| store.settings.display_mode().ok());
            let scale = crate::theme::scale(saved.unwrap_or_default());
            window.set_rem_size(gpui::px(crate::theme::BASE_REM * scale));
            // El formulario de perfil ya depende de esto (CA-61.2).
            let languages = (self.services.store.as_ref().ok())
                .and_then(|store| store.settings.languages().ok());
            cx.set_global(Languages(languages.unwrap_or(true)));
            // Si no se puede leer, apagado: consultar a otro servicio pudo haberse rechazado.
            let intros = (self.services.store.as_ref().ok())
                .and_then(|store| store.settings.skip_intros().ok());
            cx.set_global(SkipIntros(intros.unwrap_or(false)));
            // Sin poder leerlo, apagado: probar conecta con fuentes que no se han elegido.
            let test = (self.services.store.as_ref().ok())
                .and_then(|store| store.settings.test_sources().ok());
            cx.set_global(TestSources(test.unwrap_or(false)));
            let count = (self.services.store.as_ref().ok())
                .and_then(|store| store.settings.test_count().ok());
            cx.set_global(TestCount(count.unwrap_or(DEFAULT_TEST_COUNT)));
            let avatar = (self.services.store.as_ref().ok())
                .and_then(|store| store.settings.live_avatar().ok());
            cx.set_global(LiveAvatar(avatar.unwrap_or(true)));
            let monitor = (self.services.store.as_ref().ok())
                .and_then(|store| store.settings.resource_monitor().ok());
            Monitor::offer(monitor.unwrap_or(false), cx);
            let video = (self.services.store.as_ref().ok())
                .and_then(|store| store.settings.video_path().ok());
            VideoChoice::load(video.unwrap_or_default(), cx);
        }
        crate::theme::typeface(match &self.catalog {
            Some(catalog) => div().size_full().child(catalog.clone()),
            None => div().size_full().child(self.profiles.clone()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::StoreServices;
    use application::{
        ManageAddons, ManageProfiles, ManageSettings, MediaSource, TorrentEngine, TorrentError,
        Torrents,
    };
    use domain::TorrentFile;
    use gpui::{InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext};
    use infra_addons::StremioAddons;
    use infra_store::SqliteStore;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[path = "library_tests.rs"]
    mod library_tests;

    #[cfg(target_os = "windows")]
    mod gamepad {
        use super::*;
        use crate::input::gamepad::{
            Command::{Activate, Back, Down, Left, Right, Up},
            connect_for_test,
        };
        use application::{BrowseCatalog, MetadataError, MetadataProvider};
        use domain::{Episode, Title, TitleDetails, TitleKind};
        use gpui::VisualTestContext;

        struct Metadata;

        impl MetadataProvider for Metadata {
            fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
                Ok(vec![Title {
                    original_language: None,
                    id: 1,
                    kind,
                    name: "Título de prueba".into(),
                    year: Some(2026),
                    synopsis: "Sinopsis de prueba".into(),
                    poster: Some("poster".into()),
                }])
            }

            fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
                Err(MetadataError::Unavailable("sin póster de prueba".into()))
            }

            fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
                Ok(None)
            }

            fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
                Err(MetadataError::Unauthorized)
            }

            fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
                Ok(Vec::new())
            }
        }

        fn focused(key: &str, cx: &mut VisualTestContext) {
            cx.update(|window, cx| {
                assert!(input::is_focused(key, window, cx), "foco esperado: {key}");
            });
        }

        #[gpui::test]
        fn gamepad_enters_from_the_startup_picker_and_opens_and_closes_details(
            cx: &mut TestAppContext,
        ) {
            let mut services = services(&["Ana", "Luis"]);
            services.catalog = Ok(BrowseCatalog::new(Arc::new(Metadata)));
            let (app, cx) = open(services, cx);
            let mut send = connect_for_test(cx);

            focused("profiles/tile/1", cx);
            send(Right, cx);
            focused("profiles/tile/2", cx);
            send(Activate, cx);
            assert_eq!(catalog_of(&app, cx).as_deref(), Some("Luis"));
            // Con destacado, el foco de partida es Reproducir, que abre las fuentes.
            focused("home/play", cx);
            send(Activate, cx);
            focused("sources/close", cx);
            send(Back, cx);
            focused("home/play", cx);

            cx.update(|window, cx| input::focus_for_test("catalog/movie/0", window, cx));
            send(Activate, cx);
            focused(crate::screens::sources::TRIGGER, cx);
            send(Activate, cx);
            focused("sources/close", cx);
            send(Back, cx);
            focused(crate::screens::sources::TRIGGER, cx);
            send(Back, cx);
            focused("catalog/movie/0", cx);

            send(Down, cx);
            focused("catalog/series/0", cx);
            send(Activate, cx);
            focused("series/back", cx);
            send(Back, cx);
            focused("catalog/series/0", cx);
        }

        #[gpui::test]
        fn the_streaming_space_is_chosen_with_mouse_and_gamepad(cx: &mut TestAppContext) {
            let torrents = Torrents::new(Arc::new(Engine::default()));
            let mut services = services(&["Ana"]);
            services.torrents = Ok(torrents.clone());
            let (_app, cx) = open(services, cx);
            let mut send = connect_for_test(cx);
            send(Activate, cx);
            click("shell/settings", cx);
            click("settings/sources", cx);
            assert_eq!(torrents.cache_gb(), 4);
            click("torrents/space/8", cx);
            assert_eq!(torrents.cache_gb(), 8);
            send(Right, cx);
            focused("torrents/space/16", cx);
            send(Activate, cx);
            assert_eq!(torrents.cache_gb(), 16);
            send(Up, cx);
            focused("torrents/engine", cx);
        }

        #[gpui::test]
        fn gamepad_closes_dialogs_like_escape(cx: &mut TestAppContext) {
            let engine = Arc::new(Engine::default());
            let mut services = services(&["Ana"]);
            services.torrents = Ok(Torrents::new(engine.clone()));
            let (app, cx) = open(services, cx);
            let mut send = connect_for_test(cx);

            send(Right, cx);
            focused("profiles/add", cx);
            send(Activate, cx);
            focused("profiles/field", cx);
            send(Back, cx);
            cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
            focused("profiles/add", cx);

            send(Left, cx);
            send(Activate, cx);
            assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));
            // Sin títulos no hay elemento de partida: el foco espera en la navegación (CA-54.7).
            focused("shell/home", cx);
            click("shell/settings", cx);
            click("settings/sources", cx);
            cx.update(|window, cx| input::focus_for_test("torrents/engine", window, cx));
            send(Activate, cx);
            focused("torrents/reject", cx);
            send(Back, cx);
            cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
            focused("torrents/engine", cx);
            assert!(!engine.is_on());
        }
    }

    #[gpui::test]
    fn changing_provider_keeps_the_place_and_drops_late_answers(cx: &mut TestAppContext) {
        use crate::compose::ProviderSetup;
        use crate::settings::Section;
        use crate::shell::Destination;
        use application::{
            BrowseCatalog, CatalogPage, CatalogProvider, Genre, LinkProbe, MetadataError,
            MetadataProvider, MetadataSource, SearchError, SearchFilter, SearchProvider,
            SpeedSample,
        };
        use domain::{Episode, Title, TitleDetails, TitleKind};

        struct Named(&'static str);
        impl MetadataProvider for Named {
            fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
                Ok(vec![Title {
                    original_language: None,
                    id: 1,
                    kind,
                    name: self.0.into(),
                    year: Some(2026),
                    synopsis: "Sinopsis".into(),
                    poster: Some("poster".into()),
                }])
            }
            fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
                Ok(Vec::new())
            }
            fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
                Ok(None)
            }
            fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
                Err(MetadataError::Unavailable(String::new()))
            }
            fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
                Ok(Vec::new())
            }
        }
        impl CatalogProvider for Named {
            fn genres(&self, _: TitleKind) -> Result<Vec<Genre>, MetadataError> {
                Ok(Vec::new())
            }
            fn discover(
                &self,
                _: TitleKind,
                _: Option<u32>,
                _: std::num::NonZeroU16,
            ) -> Result<CatalogPage, MetadataError> {
                Ok(CatalogPage {
                    entries: Vec::new(),
                    next_page: None,
                })
            }

            fn identify(
                &self,
                _: TitleKind,
                _: &str,
                tmdb_id: Option<u64>,
            ) -> Result<Option<u64>, MetadataError> {
                Ok(tmdb_id)
            }
        }
        impl SearchProvider for Named {
            fn search(&self, _: &str, _: SearchFilter) -> Result<Vec<Title>, SearchError> {
                Ok(Vec::new())
            }
        }
        impl LinkProbe for Named {
            fn sample(&self, _: &str) -> Result<SpeedSample, MetadataError> {
                Err(MetadataError::Unavailable(String::new()))
            }
        }

        let database = Arc::new(SqliteStore::open(Path::new(":memory:")).unwrap());
        let next = ProviderSetup::new(database.clone(), database)
            .bundle(MetadataSource::Tmdb, Arc::new(Named("Nuevo")));
        let mut services = services(&["Ana"]);
        services.catalog = Ok(BrowseCatalog::new(Arc::new(Named("Anterior"))));
        let (app, cx) = open(services, cx);
        // Sin drenar el executor: las respuestas del proveedor anterior siguen pendientes.
        app.update(cx, |app, cx| {
            app.enter(
                domain::Profile {
                    id: domain::ProfileId(1),
                    name: "Ana".into(),
                    preferences: Default::default(),
                },
                cx,
            );
            let view = app.catalog.clone().unwrap();
            view.update(cx, |view, cx| {
                view.restore((Destination::Settings, Section::Metadata), cx);
                view.metadata.update(cx, |_, cx| cx.emit(next.clone()));
            });
        });
        cx.run_until_parked();
        let view = app.read_with(cx, |app, _| app.catalog.clone().unwrap());
        view.read_with(cx, |view, _| {
            assert!(view.place() == (Destination::Settings, Section::Metadata));
            assert!(!view.featured_names().is_empty());
            assert!(view.featured_names().iter().all(|name| name == "Nuevo"));
        });
        cx.update(|window, cx| assert!(input::is_focused("settings/metadata", window, cx)));
    }

    /// Motor que solo recuerda si está encendido.
    #[derive(Default)]
    struct Engine(AtomicBool);

    impl TorrentEngine for Engine {
        fn is_on(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
        fn turn_on(&self) -> Result<(), TorrentError> {
            self.0.store(true, Ordering::SeqCst);
            Ok(())
        }
        fn turn_off(&self) {
            self.0.store(false, Ordering::SeqCst);
        }
        fn open(&self, _: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
            Err(TorrentError::Off)
        }
    }

    fn services(names: &[&str]) -> Services {
        Services {
            catalog: Err("sin catálogo".into()),
            discover: Err("sin catálogo".into()),
            store: Ok(store(names)),
            search: Err("sin búsqueda".into()),
            player: Err("sin reproductor".into()),
            torrents: Err("sin motor".into()),
        }
    }

    /// Perfiles que ya contestaron la pregunta del idioma, salvo los de `new_store`.
    fn store(names: &[&str]) -> StoreServices {
        let store = new_store(names);
        for profile in store.profiles.list().unwrap() {
            store
                .settings
                .set_source_prefs(profile.id, SourcePrefs::default())
                .unwrap();
        }
        store
    }

    fn new_store(names: &[&str]) -> StoreServices {
        let database = Arc::new(SqliteStore::open(Path::new(":memory:")).unwrap());
        let profiles = ManageProfiles::new(database.clone());
        for name in names {
            profiles.create(name).unwrap();
        }
        StoreServices {
            setup: None,
            addons: ManageAddons::new(Arc::new(StremioAddons), database.clone()),
            profiles,
            progress: application::ManageProgress::new(database.clone()),
            collections: application::ManageCollections::new(database.clone()),
            languages: database.clone(),
            settings: ManageSettings::new(database),
            storage: None,
            streams: Err("sin fuentes".into()),
        }
    }

    fn open(
        services: Services,
        cx: &mut TestAppContext,
    ) -> (Entity<AppRoot>, &mut gpui::VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        cx.add_window_view(|_, cx| {
            AppRoot::new(
                services,
                Err("sin biblioteca".into()),
                Arc::new(|| panic!("almacén abierto")),
                cx,
            )
        })
    }

    fn catalog_of(app: &Entity<AppRoot>, cx: &mut gpui::VisualTestContext) -> Option<String> {
        app.read_with(cx, |app, cx| {
            let catalog = app.catalog.as_ref()?;
            Some(catalog.read(cx).profile_name().to_owned())
        })
    }

    fn click(key: &str, cx: &mut gpui::VisualTestContext) {
        let at = cx.update(|_, cx| input::center_for_test(key, cx));
        cx.simulate_click(at, Modifiers::default());
    }

    // Despacha el clic sin drenar el executor: el motor termina después de la siguiente entrada.
    fn click_before_tasks(key: &str, cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let position = input::center_for_test(key, cx);
            let down = MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            };
            let up = MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(down.to_platform_input(), cx);
            window.dispatch_event(up.to_platform_input(), cx);
        });
    }

    #[gpui::test]
    fn the_picker_measures_with_the_saved_mode_from_the_start(cx: &mut TestAppContext) {
        let saved = services(&["ana"]);
        let settings = &saved.store.as_ref().unwrap().settings;
        settings
            .set_display_mode(application::DisplayMode::Television)
            .unwrap();
        let (_, cx) = open(saved, cx);
        cx.update(|window, _| assert_eq!(window.rem_size(), gpui::px(20.)));
    }

    #[gpui::test]
    fn the_first_profile_opens_the_catalog_and_reappears_in_the_picker(cx: &mut TestAppContext) {
        let (app, cx) = open(services(&[]), cx);
        assert_eq!(catalog_of(&app, cx), None);
        // La barra no se pinta en la selección de perfiles (CA-09.5).
        cx.update(|_, cx| assert!(!input::is_painted_for_test("shell/home", cx)));

        cx.simulate_keystrokes("a n a enter");
        cx.run_until_parked();

        // El formulario ya preguntó el idioma: no hay otra pantalla (CA-66.7).
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("ana"));
        cx.update(|_, cx| assert!(input::is_painted_for_test("shell/home", cx)));
        click("shell/avatar", cx);
        assert_eq!(catalog_of(&app, cx), None);
        cx.update(|window, cx| assert!(input::is_focused("profiles/tile/1", window, cx)));
        cx.simulate_keystrokes("enter");
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("ana"));
    }

    #[gpui::test]
    fn switching_profile_waits_for_torrent_startup_and_shutdown(cx: &mut TestAppContext) {
        let engine = Arc::new(Engine::default());
        let mut services = services(&["Ana", "Luis"]);
        services.torrents = Ok(Torrents::new(engine.clone()));
        let (app, cx) = open(services, cx);
        cx.simulate_keystrokes("enter");
        click("shell/settings", cx);
        click("settings/sources", cx);
        click("torrents/engine", cx);
        click_before_tasks("torrents/accept", cx);
        click_before_tasks("shell/avatar", cx);
        assert!(!engine.is_on());

        cx.run_until_parked();
        assert!(engine.is_on());
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));

        click_before_tasks("shell/avatar", cx);
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));
        assert!(engine.is_on());
        cx.run_until_parked();

        assert!(!engine.is_on());
        assert_eq!(catalog_of(&app, cx), None);
        cx.simulate_keystrokes("right enter");
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Luis"));
        assert!(!engine.is_on());
    }

    /// CA-07.6 y CA-07.7: la casilla evita volver a preguntar, también al cambiar de perfil, y
    /// «Desactivar» lo deshace.
    #[gpui::test]
    fn keeping_torrents_on_survives_until_they_are_turned_off_by_hand(cx: &mut TestAppContext) {
        let engine = Arc::new(Engine::default());
        let mut services = services(&["Ana", "Luis"]);
        let settings = services.store.as_ref().unwrap().settings.clone();
        services.torrents = Ok(Torrents::new(engine.clone()).remembering(settings.clone()));
        let (app, cx) = open(services, cx);
        let kept = || settings.torrents_always_on().unwrap();
        let ask = |cx: &mut gpui::VisualTestContext| {
            click("shell/settings", cx);
            click("settings/sources", cx);
            click("torrents/engine", cx);
        };
        cx.simulate_keystrokes("enter");
        assert!(!engine.is_on(), "sin permiso guardado, apagado");

        // Marcarla y cancelar no guarda nada, y la próxima vez vuelve a salir vacía.
        ask(cx);
        click("torrents/keep", cx);
        click("torrents/reject", cx);
        assert!(!kept() && !engine.is_on());
        click("torrents/engine", cx);
        click("torrents/accept", cx);
        assert!(!kept() && engine.is_on());
        click("torrents/engine", cx);
        assert!(!engine.is_on());

        click("torrents/engine", cx);
        // También con el teclado: la casilla está encima de los botones.
        cx.simulate_keystrokes("up enter");
        click("torrents/accept", cx);
        assert!(kept() && engine.is_on());

        click("shell/avatar", cx);
        assert_eq!(catalog_of(&app, cx), None);
        assert!(!engine.is_on(), "apagado mientras se elige perfil");
        cx.simulate_keystrokes("right enter");
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Luis"));
        cx.run_until_parked();
        assert!(engine.is_on(), "encendido sin preguntar");
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));

        click("shell/settings", cx);
        click("settings/sources", cx);
        click("torrents/engine", cx);
        assert!(!kept() && !engine.is_on());
    }

    /// CA-74.1.
    #[gpui::test]
    fn f11_toggles_fullscreen_on_every_screen(cx: &mut TestAppContext) {
        let (app, cx) = open(services(&["Ana"]), cx);
        let toggles = |place: &str, cx: &mut gpui::VisualTestContext| {
            for on in [true, false] {
                cx.simulate_keystrokes("f11");
                cx.update(|window, _| assert_eq!(window.is_fullscreen(), on, "{place}"));
            }
        };
        toggles("perfiles", cx);
        click("profiles/add", cx);
        cx.update(|window, cx| assert!(input::is_focused("profiles/field", window, cx)));
        toggles("un campo dentro de un diálogo", cx);
        cx.simulate_keystrokes("escape");
        click("profiles/tile/1", cx);
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));
        toggles("catálogo", cx);
        click("shell/settings", cx);
        toggles("Configuración", cx);
    }

    #[gpui::test]
    fn retrying_the_store_recovers_the_picker_without_restarting(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let services = Services {
            store: Err("almacén ocupado".into()),
            ..services(&[])
        };
        let open_store: OpenStore = {
            let attempts = std::sync::Mutex::new(0);
            Arc::new(move || {
                let mut attempts = attempts.lock().unwrap();
                *attempts += 1;
                if *attempts == 1 {
                    Err("almacén aún ocupado".into())
                } else {
                    Ok((
                        store(&["Ana"]),
                        ManageLibrary::new(Arc::new(
                            SqliteStore::open(Path::new(":memory:")).unwrap(),
                        )),
                    ))
                }
            })
        };
        let (app, cx) = cx.add_window_view(|_, cx| {
            AppRoot::new(services, Err("almacén ocupado".into()), open_store, cx)
        });
        click("profiles/retry", cx);
        assert_eq!(catalog_of(&app, cx), None);
        click("profiles/retry", cx);
        cx.update(|window, cx| assert!(input::is_focused("profiles/tile/1", window, cx)));
        cx.simulate_keystrokes("enter");
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));
    }

    /// CA-66.7: se pregunta la primera vez, Atrás no guarda y «Continuar» guarda también
    /// «Sin preferencia».
    #[gpui::test]
    fn a_profile_that_never_chose_is_asked_once(cx: &mut TestAppContext) {
        let services = Services {
            store: Ok(new_store(&["Ana", "Luis"])),
            ..services(&[])
        };
        let settings = services.store.as_ref().unwrap().settings.clone();
        // Luis ya tenía su idioma.
        let profiles = &services.store.as_ref().unwrap().profiles;
        let luis = profiles.list().unwrap()[1].id;
        let chosen = domain::Preferences {
            audio: Some(domain::AudioPreference::Original),
            subtitles: None,
        };
        profiles.set_preferences(luis, chosen).unwrap();
        let (app, cx) = open(services, cx);
        cx.run_until_parked();
        let asked =
            |cx: &mut gpui::VisualTestContext| cx.debug_bounds("profiles-question").is_some();
        let focused = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| assert!(input::is_focused(key, window, cx), "{key}"));
        };

        cx.simulate_keystrokes("enter");
        assert!(asked(cx));
        focused("profiles/audio/latino", cx);
        cx.simulate_keystrokes("escape");
        assert!(!asked(cx));
        focused("profiles/tile/1", cx);
        assert_eq!(catalog_of(&app, cx), None);
        assert_eq!(settings.source_prefs(ProfileId(1)).unwrap(), None);

        cx.simulate_keystrokes("enter");
        click("profiles/continue", cx);
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));
        assert_eq!(
            settings.source_prefs(ProfileId(1)).unwrap(),
            Some(SourcePrefs::default())
        );
        click("shell/avatar", cx);
        cx.simulate_keystrokes("enter");
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));

        click("shell/avatar", cx);
        cx.simulate_keystrokes("right enter");
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Luis"));
    }

    /// CA-66.12: con lo del idioma apagado no se pregunta.
    #[gpui::test]
    fn with_languages_off_nobody_is_asked(cx: &mut TestAppContext) {
        let services = Services {
            store: Ok(new_store(&["Ana"])),
            ..services(&[])
        };
        services
            .store
            .as_ref()
            .unwrap()
            .settings
            .set_languages(false)
            .unwrap();
        let (app, cx) = open(services, cx);
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));
    }

    #[gpui::test]
    fn choosing_a_profile_opens_the_catalog_and_the_avatar_goes_back(cx: &mut TestAppContext) {
        let (app, cx) = open(services(&["Ana", "Luis"]), cx);
        cx.run_until_parked();
        assert_eq!(catalog_of(&app, cx), None);

        cx.simulate_keystrokes("right enter");
        cx.run_until_parked();
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Luis"));

        click("shell/avatar", cx);

        assert_eq!(catalog_of(&app, cx), None);
        cx.update(|window, cx| assert!(input::is_focused("profiles/tile/1", window, cx)));
    }
}
