//! Favoritos y pendientes de un perfil local (HU-24).

use domain::{ProfileId, Title, TitleKind};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryList {
    Favorites,
    Watchlist,
}

/// Datos de una tarjeta guardada. El tipo y el id de TMDB identifican su ficha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTitle {
    pub kind: TitleKind,
    pub id: u64,
    pub name: String,
    pub poster: Option<String>,
}

impl From<&Title> for SavedTitle {
    fn from(title: &Title) -> Self {
        Self {
            kind: title.kind,
            id: title.id,
            name: title.name.clone(),
            poster: title.poster.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LibraryError {
    #[error("no se pudo leer o guardar la biblioteca: {0}")]
    Storage(String),
}

pub trait LibraryStore: Send + Sync {
    /// Añadir un título presente conserva su posición y los datos guardados.
    fn add(
        &self,
        profile: ProfileId,
        list: LibraryList,
        title: &SavedTitle,
    ) -> Result<(), LibraryError>;

    /// Quitar un título ausente deja la lista como está.
    fn remove(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<(), LibraryError>;

    fn contains(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<bool, LibraryError>;

    /// Títulos del perfil y de la lista, del primero al último añadido.
    fn list(&self, profile: ProfileId, list: LibraryList) -> Result<Vec<SavedTitle>, LibraryError>;
}

#[derive(Clone)]
pub struct ManageLibrary(Arc<dyn LibraryStore>);

impl ManageLibrary {
    pub fn new(store: Arc<dyn LibraryStore>) -> Self {
        Self(store)
    }

    pub fn add(
        &self,
        profile: ProfileId,
        list: LibraryList,
        title: &Title,
    ) -> Result<(), LibraryError> {
        self.0.add(profile, list, &SavedTitle::from(title))
    }

    pub fn remove(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<(), LibraryError> {
        self.0.remove(profile, list, kind, id)
    }

    pub fn contains(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<bool, LibraryError> {
        self.0.contains(profile, list, kind, id)
    }

    pub fn list(
        &self,
        profile: ProfileId,
        list: LibraryList,
    ) -> Result<Vec<SavedTitle>, LibraryError> {
        self.0.list(profile, list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Debug, PartialEq, Eq)]
    enum Call {
        Add(ProfileId, LibraryList, SavedTitle),
        Contains(ProfileId, LibraryList, TitleKind, u64),
        List(ProfileId, LibraryList),
        Remove(ProfileId, LibraryList, TitleKind, u64),
    }

    struct StoreDouble {
        calls: Mutex<Vec<Call>>,
        title: SavedTitle,
    }

    impl LibraryStore for StoreDouble {
        fn add(
            &self,
            profile: ProfileId,
            list: LibraryList,
            title: &SavedTitle,
        ) -> Result<(), LibraryError> {
            self.calls
                .lock()
                .unwrap()
                .push(Call::Add(profile, list, title.clone()));
            Ok(())
        }

        fn contains(
            &self,
            profile: ProfileId,
            list: LibraryList,
            kind: TitleKind,
            id: u64,
        ) -> Result<bool, LibraryError> {
            self.calls
                .lock()
                .unwrap()
                .push(Call::Contains(profile, list, kind, id));
            Ok(true)
        }

        fn list(
            &self,
            profile: ProfileId,
            list: LibraryList,
        ) -> Result<Vec<SavedTitle>, LibraryError> {
            self.calls.lock().unwrap().push(Call::List(profile, list));
            Ok(vec![self.title.clone()])
        }

        fn remove(
            &self,
            profile: ProfileId,
            list: LibraryList,
            kind: TitleKind,
            id: u64,
        ) -> Result<(), LibraryError> {
            self.calls
                .lock()
                .unwrap()
                .push(Call::Remove(profile, list, kind, id));
            Err(LibraryError::Storage("sin acceso".into()))
        }
    }

    #[test]
    fn forwards_profile_and_list_and_only_saves_card_data() {
        let title = Title {
            original_language: None,
            kind: TitleKind::Series,
            id: 42,
            name: "Serie".into(),
            year: Some(2026),
            synopsis: "Sinopsis".into(),
            poster: Some("https://example.com/poster.jpg".into()),
        };
        let saved = SavedTitle {
            kind: title.kind,
            id: title.id,
            name: title.name.clone(),
            poster: title.poster.clone(),
        };
        let store = Arc::new(StoreDouble {
            calls: Mutex::default(),
            title: saved.clone(),
        });
        let library = ManageLibrary::new(store.clone());
        let profile = ProfileId(7);
        let list = LibraryList::Watchlist;

        library.add(profile, list, &title).unwrap();
        assert!(
            library
                .contains(profile, list, title.kind, title.id)
                .unwrap()
        );
        assert_eq!(
            library.list(profile, list).unwrap().as_slice(),
            std::slice::from_ref(&saved)
        );
        assert_eq!(
            library.remove(profile, list, title.kind, title.id),
            Err(LibraryError::Storage("sin acceso".into()))
        );
        assert_eq!(
            *store.calls.lock().unwrap(),
            [
                Call::Add(profile, list, saved),
                Call::Contains(profile, list, title.kind, title.id),
                Call::List(profile, list),
                Call::Remove(profile, list, title.kind, title.id),
            ]
        );
    }
}
