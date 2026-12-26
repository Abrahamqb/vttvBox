use super::*;
use application::{Collection, CollectionError, CollectionId, CollectionStore};

#[derive(Default)]
pub(super) struct Collections(Mutex<Vec<StoredCollection>>);

struct StoredCollection {
    profile: ProfileId,
    collection: Collection,
    titles: Vec<SavedTitle>,
}

/// Como el almacén real: nombre único por perfil sin distinguir mayúsculas.
fn taken(
    item: &StoredCollection,
    profile: ProfileId,
    name: &str,
    own: Option<CollectionId>,
) -> bool {
    item.profile == profile
        && Some(item.collection.id) != own
        && item.collection.name.to_lowercase() == name.to_lowercase()
}

impl Collections {
    fn with_collection<T>(
        &self,
        profile: ProfileId,
        id: CollectionId,
        f: impl FnOnce(&mut StoredCollection) -> T,
    ) -> Result<T, CollectionError> {
        self.0
            .lock()
            .unwrap()
            .iter_mut()
            .find(|item| (item.profile, item.collection.id) == (profile, id))
            .map(f)
            .ok_or(CollectionError::NotFound)
    }
}

impl CollectionStore for Collections {
    fn create(&self, profile: ProfileId, name: &str) -> Result<CollectionId, CollectionError> {
        let mut records = self.0.lock().unwrap();
        if records.iter().any(|item| taken(item, profile, name, None)) {
            return Err(CollectionError::DuplicateName);
        }
        let id = CollectionId(records.last().map_or(1, |item| item.collection.id.0 + 1));
        records.push(StoredCollection {
            profile,
            collection: Collection {
                id,
                name: name.to_owned(),
                title_count: 0,
            },
            titles: Vec::new(),
        });
        Ok(id)
    }

    fn rename(
        &self,
        profile: ProfileId,
        id: CollectionId,
        name: &str,
    ) -> Result<(), CollectionError> {
        if self
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|item| taken(item, profile, name, Some(id)))
        {
            return Err(CollectionError::DuplicateName);
        }
        self.with_collection(profile, id, |item| item.collection.name = name.to_owned())
    }

    fn delete(&self, profile: ProfileId, id: CollectionId) -> Result<(), CollectionError> {
        self.0
            .lock()
            .unwrap()
            .retain(|item| (item.profile, item.collection.id) != (profile, id));
        Ok(())
    }

    fn list(&self, profile: ProfileId) -> Result<Vec<Collection>, CollectionError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|item| item.profile == profile)
            .map(|item| {
                let mut collection = item.collection.clone();
                collection.title_count = item.titles.len() as u64;
                collection
            })
            .collect())
    }

    fn add_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        title: &SavedTitle,
    ) -> Result<(), CollectionError> {
        self.with_collection(profile, id, |item| {
            if !item
                .titles
                .iter()
                .any(|saved| (saved.kind, saved.id) == (title.kind, title.id))
            {
                item.titles.push(title.clone());
            }
        })
    }

    fn remove_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        kind: TitleKind,
        title_id: u64,
    ) -> Result<(), CollectionError> {
        self.with_collection(profile, id, |item| {
            item.titles
                .retain(|title| (title.kind, title.id) != (kind, title_id));
        })
    }

    fn list_titles(
        &self,
        profile: ProfileId,
        id: CollectionId,
    ) -> Result<Vec<SavedTitle>, CollectionError> {
        self.with_collection(profile, id, |item| item.titles.clone())
    }
}

fn active(cx: &mut VisualTestContext) -> ProfileId {
    cx.update(|_, cx| crate::screens::library::ActiveLibrary::get(cx).unwrap().0)
}

#[gpui::test]
fn collections_edit_titles_and_keep_saved_lists_and_profiles_independent(cx: &mut TestAppContext) {
    let collections = Arc::new(Collections::default());
    let lists = Arc::new(Lists::default());
    let cx = open_with_collections(cx, lists.clone(), collections.clone());
    let profile = active(cx);
    let id = CollectionId(1);

    click("shell/library", cx);
    click("library/collections", cx);
    click("collections/new", cx);
    focused("collection-name/field", cx);
    cx.simulate_keystrokes("enter");
    focused("collection-name/field", cx);
    assert!(collections.list(profile).unwrap().is_empty());
    cx.simulate_keystrokes("v i a j e s enter");
    focused("collections/new", cx);
    assert_eq!(collections.list(profile).unwrap()[0].name, "viajes");
    click("collections/1", cx);
    focused("collections/back", cx);
    marked("collection-empty", cx);
    click("collections/rename", cx);
    focused("collection-name/field", cx);
    cx.simulate_keystrokes("ctrl-a m a r enter");
    focused("collections/rename", cx);
    assert_eq!(collections.list(profile).unwrap()[0].name, "mar");
    cx.simulate_keystrokes("escape");
    focused("collections/1", cx);
    // CA-70.10: la tarjeta se anuncia con su nombre.
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (nodes, _) = cx.update(|window, _| input::accessible_for_test(window));
    assert!(
        nodes.iter().any(|n| n == "Button mar, 0 títulos"),
        "{nodes:?}"
    );

    click("shell/home", cx);
    click("catalog/movie/0", cx);
    click("add-to/open", cx);
    marked("add-to-collection/1-○", cx);
    click("add-to/collection/1", cx);
    marked("add-to-collection/1-✓", cx);
    click("add-to/favorites", cx);
    click("add-to/watchlist", cx);
    click("add-to/new-collection", cx);
    focused("collection-name/field", cx);
    cx.simulate_keystrokes("o t r a enter");
    focused("add-to/new-collection", cx);
    click("add-to/collection/2", cx);
    marked("add-to-collection/2-✓", cx);
    cx.simulate_keystrokes("escape");
    focused("add-to/open", cx);
    click("movie/back", cx);

    click("shell/library", cx);
    click("collections/1", cx);
    click("collections/1/Movie/1", cx);
    click("movie/back", cx);
    focused("collections/1/Movie/1", cx);
    click("collections/1/Movie/1/remove", cx);
    marked("collection-empty", cx);
    assert!(collections.list_titles(profile, id).unwrap().is_empty());
    assert_eq!(
        collections
            .list_titles(profile, CollectionId(2))
            .unwrap()
            .len(),
        1
    );
    click("collections/back", cx);
    click("collections/2", cx);
    click("collections/delete", cx);
    focused("collection-dialog/cancel", cx);
    cx.simulate_keystrokes("escape");
    focused("collections/delete", cx);
    assert_eq!(collections.list(profile).unwrap().len(), 2);
    click("collections/delete", cx);
    click("collection-dialog/submit", cx);
    assert_eq!(collections.list(profile).unwrap().len(), 1);
    for list in [LibraryList::Favorites, LibraryList::Watchlist] {
        assert!(lists.contains(profile, list, TitleKind::Movie, 1).unwrap());
    }

    click("shell/avatar", cx);
    cx.simulate_keystrokes("right enter");
    assert_ne!(active(cx), profile);
    click("shell/library", cx);
    click("library/collections", cx);
    cx.update(|_, cx| assert!(!input::is_painted_for_test("collections/1", cx)));
    click("collections/new", cx);
    cx.simulate_keystrokes("m a r enter");
    assert_eq!(collections.list(active(cx)).unwrap()[0].name, "mar");
    assert_eq!(collections.list(profile).unwrap()[0].id, id);
}

#[cfg(target_os = "windows")]
#[gpui::test]
fn gamepad_opens_a_collection_and_keeps_focus_inside_delete_confirmation(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command::*, connect_for_test};

    let collections = Arc::new(Collections::default());
    let cx = open_with_collections(cx, Arc::new(Lists::default()), collections.clone());
    collections.create(active(cx), "Mar").unwrap();
    click("shell/library", cx);
    click("library/collections", cx);
    let mut send = connect_for_test(cx);

    cx.update(|window, cx| input::focus_for_test("collections/1", window, cx));
    send(Activate, cx);
    focused("collections/back", cx);
    send(Right, cx);
    focused("collections/rename", cx);
    send(Right, cx);
    focused("collections/delete", cx);
    send(Activate, cx);
    focused("collection-dialog/cancel", cx);
    send(Right, cx);
    focused("collection-dialog/submit", cx);
    send(Back, cx);
    focused("collections/delete", cx);
    send(Back, cx);
    focused("collections/1", cx);
}

#[gpui::test]
fn duplicate_names_show_an_error_in_both_forms(cx: &mut TestAppContext) {
    const ERROR: &str = "ya existe una colección con ese nombre en el perfil";
    let cx = open_with_collections(
        cx,
        Arc::new(Lists::default()),
        Arc::new(Collections::default()),
    );
    click("shell/library", cx);
    click("library/collections", cx);
    for _ in 0..2 {
        click("collections/new", cx);
        cx.simulate_keystrokes("m a r enter");
    }
    assert!(
        cx.debug_bounds("collection-name-error:Ya existe una colección con ese nombre.")
            .is_some(),
        "{ERROR}"
    );
    cx.simulate_keystrokes("escape");

    click("shell/home", cx);
    click("catalog/movie/0", cx);
    click("add-to/open", cx);
    click("add-to/new-collection", cx);
    cx.simulate_keystrokes("M A R enter");
    assert!(
        cx.debug_bounds("collection-name-error:Ya existe una colección con ese nombre.")
            .is_some(),
        "{ERROR}"
    );
}

#[gpui::test]
fn keyboard_reaches_the_last_of_many_collections_in_add_to(cx: &mut TestAppContext) {
    let collections = Arc::new(Collections::default());
    let cx = open_with_collections(cx, Arc::new(Lists::default()), collections.clone());
    let profile = active(cx);
    for n in 1..=30 {
        collections.create(profile, &format!("c{n}")).unwrap();
    }
    click("catalog/movie/0", cx);
    click("add-to/open", cx);
    focused("add-to/favorites", cx);
    // Favoritos y Pendientes preceden a las 30 colecciones.
    for _ in 0..31 {
        cx.simulate_keystrokes("down");
    }
    focused("add-to/collection/30", cx);
}

/// CA-56.3 a CA-56.5: con muchas colecciones «Nueva colección» sigue a la vista, la lista dice
/// que hay más y el clic en el velo cierra; dentro del panel, no.
#[gpui::test]
fn add_to_keeps_new_collection_in_view_and_closes_only_from_outside(cx: &mut TestAppContext) {
    let collections = Arc::new(Collections::default());
    let cx = open_with_collections(cx, Arc::new(Lists::default()), collections.clone());
    let profile = active(cx);
    for n in 1..=30 {
        collections.create(profile, &format!("c{n}")).unwrap();
    }
    click("catalog/movie/0", cx);
    click("add-to/open", cx);
    cx.run_until_parked();

    let window = cx.update(|window, _| window.viewport_size());
    let panel = cx.debug_bounds("add-to-panel").expect("el panel");
    let new = cx.debug_bounds("add-to-new").expect("Nueva colección");
    assert!(new.bottom() <= window.height, "{new:?}");
    assert!(cx.debug_bounds("list-more").is_some());
    assert_eq!(panel.size.height, window.height);

    cx.simulate_click(
        gpui::point(panel.left() + gpui::px(4.), panel.top() + gpui::px(4.)),
        gpui::Modifiers::default(),
    );
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("add-to")));

    cx.simulate_click(
        gpui::point(panel.left() / 2., window.height / 2.),
        gpui::Modifiers::default(),
    );
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focused("add-to/open", cx);
}
