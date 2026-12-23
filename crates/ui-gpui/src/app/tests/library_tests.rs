use super::*;

#[path = "collection_tests.rs"]
mod collection_tests;
use application::{
    BrowseCatalog, LibraryError, LibraryList, LibraryStore, MetadataError, MetadataProvider,
    SavedTitle,
};
use domain::{ProfileId, Title, TitleDetails, TitleKind};
use gpui::VisualTestContext;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
struct Lists {
    entries: Mutex<Vec<(ProfileId, LibraryList, SavedTitle)>>,
    fail_writes: AtomicBool,
}

impl Lists {
    fn check_write(&self) -> Result<(), LibraryError> {
        if self.fail_writes.load(Ordering::Relaxed) {
            return Err(LibraryError::Storage(
                "escritura de prueba rechazada".into(),
            ));
        }
        Ok(())
    }
}

impl LibraryStore for Lists {
    fn add(
        &self,
        profile: ProfileId,
        list: LibraryList,
        title: &SavedTitle,
    ) -> Result<(), LibraryError> {
        self.check_write()?;
        let mut entries = self.entries.lock().unwrap();
        if !entries
            .iter()
            .any(|(p, l, t)| (*p, *l, t.kind, t.id) == (profile, list, title.kind, title.id))
        {
            entries.push((profile, list, title.clone()));
        }
        Ok(())
    }

    fn remove(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<(), LibraryError> {
        self.check_write()?;
        self.entries
            .lock()
            .unwrap()
            .retain(|(p, l, t)| (*p, *l, t.kind, t.id) != (profile, list, kind, id));
        Ok(())
    }

    fn contains(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<bool, LibraryError> {
        Ok(self
            .list(profile, list)?
            .iter()
            .any(|title| (title.kind, title.id) == (kind, id)))
    }

    fn list(&self, profile: ProfileId, list: LibraryList) -> Result<Vec<SavedTitle>, LibraryError> {
        Ok(self
            .entries
            .lock()
            .unwrap()
            .iter()
            .filter(|(p, l, _)| (*p, *l) == (profile, list))
            .map(|(_, _, title)| title.clone())
            .collect())
    }
}

struct Metadata;

impl MetadataProvider for Metadata {
    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
        Ok(vec![Title {
            original_language: None,
            id: 1,
            kind,
            name: match kind {
                TitleKind::Movie => "Película de prueba",
                TitleKind::Series => "Serie de prueba",
            }
            .into(),
            year: Some(2026),
            synopsis: "Sinopsis de prueba".into(),
            poster: Some("poster-prueba".into()),
        }])
    }

    fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
        Err(MetadataError::Unavailable("sin póster de prueba".into()))
    }

    fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
        Ok(None)
    }

    fn episodes(&self, _: u64, _: u16) -> Result<Vec<domain::Episode>, MetadataError> {
        Ok(vec![])
    }

    fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
        Err(MetadataError::Unavailable("sin temporadas".into()))
    }
}

fn open(cx: &mut TestAppContext) -> &mut VisualTestContext {
    open_with_lists(cx, Arc::new(Lists::default()))
}

fn open_with_lists(cx: &mut TestAppContext, lists: Arc<Lists>) -> &mut VisualTestContext {
    open_with_collections(
        cx,
        lists,
        Arc::new(collection_tests::Collections::default()),
    )
}

fn open_with_collections(
    cx: &mut TestAppContext,
    lists: Arc<Lists>,
    collections: Arc<collection_tests::Collections>,
) -> &mut VisualTestContext {
    cx.update(|cx| cx.bind_keys(input::actions::bindings()));
    let mut services = services(&["Ana", "Luis"]);
    services.catalog = Ok(BrowseCatalog::new(Arc::new(Metadata)));
    services.store.as_mut().unwrap().collections = application::ManageCollections::new(collections);
    let (_, cx) = cx.add_window_view(|_, cx| {
        AppRoot::new(
            services,
            Ok(ManageLibrary::new(lists)),
            Arc::new(|| panic!("almacén abierto")),
            cx,
        )
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx
}

fn focused(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        assert!(input::is_focused(key, window, cx), "foco esperado: {key}");
    });
}

fn marked(key: &'static str, cx: &mut VisualTestContext) {
    assert!(cx.debug_bounds(key).is_some(), "estado esperado: {key}");
}

#[gpui::test]
fn saved_tabs_open_titles_and_removals_only_affect_the_current_profile(cx: &mut TestAppContext) {
    let cx = open(cx);
    click("catalog/movie/0", cx);
    click("add-to/open", cx);
    marked("add-to-favorites-○", cx);
    click("add-to/favorites", cx);
    marked("add-to-favorites-✓", cx);
    click("add-to/watchlist", cx);
    marked("add-to-watchlist-✓", cx);
    cx.simulate_keystrokes("escape");
    focused("add-to/open", cx);
    click("movie/back", cx);

    // La fila de series queda bajo la portada: se llega con las flechas, que desplazan Inicio.
    cx.update(|window, cx| input::focus_for_test("catalog/movie/0", window, cx));
    cx.simulate_keystrokes("down enter");
    click("add-to/open", cx);
    click("add-to/favorites", cx);
    click("add-to/close", cx);
    click("series/back", cx);
    click("shell/library", cx);
    click("library/favorites", cx);
    click("library/favorites/Movie/1", cx);
    click("add-to/open", cx);
    marked("add-to-favorites-✓", cx);
    click("add-to/favorites", cx);
    marked("add-to-favorites-○", cx);
    click("add-to/close", cx);
    click("movie/back", cx);
    cx.update(|_, cx| assert!(!input::is_painted_for_test("library/favorites/Movie/1", cx)));
    click("library/favorites/Series/1", cx);
    click("series/back", cx);
    click("library/watchlist", cx);
    assert!(cx.debug_bounds("saved-empty").is_none());

    click("shell/avatar", cx);
    cx.simulate_keystrokes("right enter");
    click("shell/library", cx);
    for tab in ["library/favorites", "library/watchlist"] {
        click(tab, cx);
        assert!(cx.debug_bounds("saved-empty").is_some());
    }

    click("shell/avatar", cx);
    cx.simulate_keystrokes("left enter");
    click("shell/library", cx);
    click("library/watchlist", cx);
    click("library/watchlist/Movie/1/remove", cx);
    assert!(cx.debug_bounds("saved-empty").is_some());
    click("library/favorites", cx);
    assert!(cx.debug_bounds("saved-empty").is_none());
    click("library/favorites/Series/1/remove", cx);
    assert!(cx.debug_bounds("saved-empty").is_some());
}

/// CA-70.9: el resumen reúne lo guardado, abre su ficha y no muestra lo que está vacío.
#[gpui::test]
fn the_library_summary_shows_only_the_lists_with_titles(cx: &mut TestAppContext) {
    let cx = open(cx);
    click("shell/library", cx);
    marked("summary-empty", cx);
    click("shell/home", cx);
    click("catalog/movie/0", cx);
    click("add-to/open", cx);
    click("add-to/watchlist", cx);
    click("add-to/close", cx);
    click("movie/back", cx);

    click("shell/library", cx);
    assert!(cx.debug_bounds("summary-empty").is_none());
    let painted = |key: &str, cx: &mut VisualTestContext| {
        cx.update(|_, cx| input::is_painted_for_test(key, cx))
    };
    assert!(!painted("library/summary/favorites/Movie/1", cx));
    click("library/summary/watchlist/Movie/1", cx);
    click("movie/back", cx);
    focused("library/summary/watchlist/Movie/1", cx);
}

#[gpui::test]
fn two_favorites_clicks_restore_the_unmarked_state_and_empty_store(cx: &mut TestAppContext) {
    let lists = Arc::new(Lists::default());
    let cx = open_with_lists(cx, lists.clone());
    click("catalog/movie/0", cx);
    click("add-to/open", cx);
    let profile = cx.update(|_, cx| crate::screens::library::ActiveLibrary::get(cx).unwrap().0);

    marked("add-to-favorites-○", cx);
    click("add-to/favorites", cx);
    marked("add-to-favorites-✓", cx);
    assert!(
        lists
            .contains(profile, LibraryList::Favorites, TitleKind::Movie, 1)
            .unwrap()
    );
    click("add-to/favorites", cx);
    marked("add-to-favorites-○", cx);
    assert!(
        lists
            .list(profile, LibraryList::Favorites)
            .unwrap()
            .is_empty()
    );
}

#[gpui::test]
fn failed_favorites_removal_shows_the_error_and_keeps_the_mark(cx: &mut TestAppContext) {
    let lists = Arc::new(Lists::default());
    let cx = open_with_lists(cx, lists.clone());
    click("catalog/movie/0", cx);
    click("add-to/open", cx);
    click("add-to/favorites", cx);
    marked("add-to-favorites-✓", cx);
    let profile = cx.update(|_, cx| crate::screens::library::ActiveLibrary::get(cx).unwrap().0);

    lists.fail_writes.store(true, Ordering::Relaxed);
    click("add-to/favorites", cx);
    marked(
        "add-to-error:No se pudo leer o guardar la biblioteca. Inténtalo de nuevo.",
        cx,
    );
    marked("add-to-favorites-✓", cx);
    assert!(
        lists
            .contains(profile, LibraryList::Favorites, TitleKind::Movie, 1)
            .unwrap()
    );
}

#[gpui::test]
fn a_click_outside_respects_add_to_modal_and_navigation_leaves_no_registration(
    cx: &mut TestAppContext,
) {
    let cx = open(cx);
    click("catalog/movie/0", cx);
    click("add-to/open", cx);

    // Fuera del panel está el velo: el clic lo cierra y no llega a «Volver» (CA-56.5).
    click("movie/back", cx);
    focused("add-to/open", cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));

    click("shell/library", cx);
    focused("shell/library", cx);
    cx.update(|_, cx| assert!(!input::has_dialog_for_test("add-to", cx)));
}

#[cfg(target_os = "windows")]
#[gpui::test]
fn gamepad_stays_in_add_to_and_returns_to_the_trigger(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command::*, connect_for_test};

    let cx = open(cx);
    click("catalog/movie/0", cx);
    let mut send = connect_for_test(cx);
    send(Right, cx);
    focused("add-to/open", cx);
    send(Activate, cx);
    focused("add-to/favorites", cx);
    send(Activate, cx);
    marked("add-to-favorites-✓", cx);
    send(Down, cx);
    focused("add-to/watchlist", cx);
    send(Down, cx);
    focused("add-to/new-collection", cx);
    send(Back, cx);
    focused("add-to/open", cx);
}
