use super::*;
use application::{
    BrowseCatalog, LibraryError, LibraryList, LibraryStore, MetadataError, MetadataProvider,
    SavedTitle,
};
use domain::{ProfileId, Title, TitleDetails, TitleKind};
use gpui::VisualTestContext;
use std::sync::Mutex;

#[derive(Default)]
struct Lists(Mutex<Vec<(ProfileId, LibraryList, SavedTitle)>>);

impl LibraryStore for Lists {
    fn add(
        &self,
        profile: ProfileId,
        list: LibraryList,
        title: &SavedTitle,
    ) -> Result<(), LibraryError> {
        self.0.lock().unwrap().push((profile, list, title.clone()));
        Ok(())
    }

    fn remove(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<(), LibraryError> {
        self.0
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
            .0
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
    cx.update(|cx| cx.bind_keys(input::actions::bindings()));
    let mut services = services(&["Ana", "Luis"]);
    services.catalog = Ok(BrowseCatalog::new(Arc::new(Metadata)));
    let (_, cx) = cx.add_window_view(|_, cx| {
        AppRoot::new(
            services,
            Ok(ManageLibrary::new(Arc::new(Lists::default()))),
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
        assert!(
            input::is_focused_for_test(key, window, cx),
            "foco esperado: {key}"
        );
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

    click("catalog/series/0", cx);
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
    focused("add-to/close", cx);
    send(Down, cx);
    focused("add-to/favorites", cx);
    send(Activate, cx);
    marked("add-to-favorites-✓", cx);
    send(Down, cx);
    send(Down, cx);
    focused("add-to/watchlist", cx);
    send(Back, cx);
    focused("add-to/open", cx);
}
