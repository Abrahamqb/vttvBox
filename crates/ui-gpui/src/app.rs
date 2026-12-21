//! Raíz de la ventana: elige entre el selector de perfiles y el catálogo del perfil activo,
//! que vive solo en memoria (AD-49, AD-51).

use crate::compose::{OpenStore, Services};
use crate::input;
use crate::screens::catalog::{CatalogView, SwitchProfile};
use crate::screens::profiles::{Chosen, ProfilesView, RetryStore};
use domain::Profile;
use gpui::{Context, Entity, Window, div, prelude::*};

pub struct AppRoot {
    services: Services,
    profiles: Entity<ProfilesView>,
    /// Catálogo del perfil elegido; sin él se muestra el selector.
    catalog: Option<Entity<CatalogView>>,
}

impl AppRoot {
    pub fn new(services: Services, open_store: OpenStore, cx: &mut Context<Self>) -> Self {
        let profiles = cx.new(|cx| ProfilesView::new(services.profiles(), cx));
        cx.subscribe(&profiles, |this, _, Chosen(profile): &Chosen, cx| {
            this.enter(profile.clone(), cx);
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
                    root.services.store = store;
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
            profiles,
            catalog: None,
        }
    }

    fn enter(&mut self, profile: Profile, cx: &mut Context<Self>) {
        input::reset(cx);
        let catalog = cx.new(|cx| CatalogView::new(self.services.clone(), profile, cx));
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
        self.profiles.update(cx, ProfilesView::show);
        cx.notify();
    }
}

impl Render for AppRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match &self.catalog {
            Some(catalog) => div().size_full().child(catalog.clone()),
            None => div().size_full().child(self.profiles.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::StoreServices;
    use crate::screens::profiles::service;
    use application::{ManageAddons, MediaSource, TorrentEngine, TorrentError, Torrents};
    use domain::TorrentFile;
    use gpui::{InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext};
    use infra_addons::StremioAddons;
    use infra_store::SqliteStore;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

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
            store: Ok(store(names)),
            player: Err("sin reproductor".into()),
            torrents: Err("sin motor".into()),
        }
    }

    fn store(names: &[&str]) -> StoreServices {
        let database = SqliteStore::open(Path::new(":memory:")).unwrap();
        StoreServices {
            addons: ManageAddons::new(Arc::new(StremioAddons), Arc::new(database)),
            profiles: service(names),
            streams: Err("sin fuentes".into()),
        }
    }

    fn open(
        services: Services,
        cx: &mut TestAppContext,
    ) -> (Entity<AppRoot>, &mut gpui::VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        cx.add_window_view(|_, cx| {
            AppRoot::new(services, Arc::new(|| panic!("almacén abierto")), cx)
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
    fn the_first_profile_opens_the_catalog_and_reappears_in_the_picker(cx: &mut TestAppContext) {
        let (app, cx) = open(services(&[]), cx);
        assert_eq!(catalog_of(&app, cx), None);

        cx.simulate_keystrokes("a n a enter");
        cx.run_until_parked();

        assert_eq!(catalog_of(&app, cx).as_deref(), Some("ana"));
        click("catalog/avatar", cx);
        assert_eq!(catalog_of(&app, cx), None);
        cx.update(|window, cx| assert!(input::is_focused_for_test("profiles/tile/1", window, cx)));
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
        click("torrents/on", cx);
        click_before_tasks("torrents/accept", cx);
        click_before_tasks("catalog/avatar", cx);
        assert!(!engine.is_on());

        cx.run_until_parked();
        assert!(engine.is_on());
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));

        click_before_tasks("catalog/avatar", cx);
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Ana"));
        assert!(engine.is_on());
        cx.run_until_parked();

        assert!(!engine.is_on());
        assert_eq!(catalog_of(&app, cx), None);
        cx.simulate_keystrokes("right enter");
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Luis"));
        assert!(!engine.is_on());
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
                    Ok(store(&["Ana"]))
                }
            })
        };
        let (app, cx) = cx.add_window_view(|_, cx| AppRoot::new(services, open_store, cx));
        click("profiles/retry", cx);
        assert_eq!(catalog_of(&app, cx), None);
        click("profiles/retry", cx);
        cx.update(|window, cx| assert!(input::is_focused_for_test("profiles/tile/1", window, cx)));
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

        click("catalog/avatar", cx);

        assert_eq!(catalog_of(&app, cx), None);
        cx.update(|window, cx| assert!(input::is_focused_for_test("profiles/tile/1", window, cx)));
    }
}
