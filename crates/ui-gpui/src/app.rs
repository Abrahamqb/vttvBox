//! Raíz de la ventana: elige entre el selector de perfiles y el catálogo del perfil activo,
//! que vive solo en memoria (AD-49, AD-51).

use crate::compose::Services;
use crate::input;
use crate::screens::catalog::{CatalogView, SwitchProfile};
use crate::screens::profiles::{Chosen, ProfilesView};
use domain::Profile;
use gpui::{Context, Entity, Window, div, prelude::*};

pub struct AppRoot {
    services: Services,
    profiles: Entity<ProfilesView>,
    /// Catálogo del perfil elegido; sin él se muestra el selector.
    catalog: Option<Entity<CatalogView>>,
}

impl AppRoot {
    pub fn new(services: Services, cx: &mut Context<Self>) -> Self {
        let profiles = cx.new(|cx| ProfilesView::new(services.profiles.clone(), cx));
        cx.subscribe(&profiles, |this, _, Chosen(profile): &Chosen, cx| {
            this.enter(profile.clone(), cx);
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
        // La ficha abierta se descarta con el catálogo: que no siga sonando.
        if let Ok(player) = &self.services.player {
            player.stop();
        }
        // El panel del catálogo siguiente arranca apagado (CA-07.5): el motor no puede quedar
        // activo sin que se vea. Apagarlo borra datos, así que va fuera del hilo de la interfaz.
        if let Ok(torrents) = self.services.torrents.clone() {
            cx.background_executor()
                .spawn(async move { torrents.turn_off() })
                .detach();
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
    use crate::screens::profiles::service;
    use application::{MediaSource, TorrentEngine, TorrentError, Torrents};
    use domain::TorrentFile;
    use gpui::{Modifiers, TestAppContext};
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
            addons: Err("sin almacén".into()),
            profiles: Ok(service(names)),
            streams: Err("sin fuentes".into()),
            player: Err("sin reproductor".into()),
            torrents: Err("sin motor".into()),
        }
    }

    fn open<'a>(
        names: &[&str],
        cx: &'a mut TestAppContext,
    ) -> (Entity<AppRoot>, &'a mut gpui::VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let services = services(names);
        cx.add_window_view(|_, cx| AppRoot::new(services, cx))
    }

    fn catalog_of(app: &Entity<AppRoot>, cx: &mut gpui::VisualTestContext) -> Option<String> {
        app.read_with(cx, |app, cx| {
            let catalog = app.catalog.as_ref()?;
            Some(catalog.read(cx).profile_name().to_owned())
        })
    }

    #[gpui::test]
    fn a_clean_install_asks_to_create_before_showing_the_catalog(cx: &mut TestAppContext) {
        let (app, cx) = open(&[], cx);
        assert_eq!(catalog_of(&app, cx), None);

        cx.simulate_keystrokes("a n a enter");
        cx.run_until_parked();

        assert_eq!(catalog_of(&app, cx).as_deref(), Some("ana"));
    }

    #[gpui::test]
    fn switching_profile_turns_the_torrent_engine_off(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let engine = Arc::new(Engine::default());
        engine.turn_on().unwrap();
        let mut services = services(&["Ana"]);
        services.torrents = Ok(Torrents::new(engine.clone()));
        let (_app, cx) = cx.add_window_view(|_, cx| AppRoot::new(services, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(engine.is_on());

        let at = cx.update(|_, cx| input::center_for_test("catalog/avatar", cx));
        cx.simulate_click(at, Modifiers::default());
        cx.run_until_parked();

        assert!(!engine.is_on());
    }

    #[gpui::test]
    fn choosing_a_profile_opens_the_catalog_and_the_avatar_goes_back(cx: &mut TestAppContext) {
        let (app, cx) = open(&["Ana", "Luis"], cx);
        cx.run_until_parked();
        assert_eq!(catalog_of(&app, cx), None);

        cx.simulate_keystrokes("right enter");
        cx.run_until_parked();
        assert_eq!(catalog_of(&app, cx).as_deref(), Some("Luis"));

        let at = cx.update(|_, cx| input::center_for_test("catalog/avatar", cx));
        cx.simulate_click(at, Modifiers::default());
        cx.run_until_parked();

        assert_eq!(catalog_of(&app, cx), None);
        cx.update(|window, cx| assert!(input::is_focused_for_test("profiles/tile/1", window, cx)));
    }
}
