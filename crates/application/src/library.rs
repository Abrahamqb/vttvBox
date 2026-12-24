//! Favoritos y pendientes de un perfil local (HU-24).

use domain::{ProfileId, Title, TitleKind};
use std::sync::Arc;

/// Listas fijas que tiene cada perfil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryList {
    /// Favoritos.
    Favorites,
    /// Pendientes de ver.
    Watchlist,
}

/// Datos de una tarjeta guardada. El tipo y el id de TMDB identifican su ficha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTitle {
    /// Si es película o serie.
    pub kind: TitleKind,
    /// Identificador del título en el catálogo.
    pub id: u64,
    /// Nombre que tenía al guardarse.
    pub name: String,
    /// Dirección de su póster, si tenía.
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

/// Error de la biblioteca de un perfil.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LibraryError {
    /// Falló el almacenamiento del dispositivo. Lleva el motivo.
    #[error("no se pudo leer o guardar la biblioteca: {0}")]
    Storage(String),
}

/// Puerto de almacenamiento de favoritos y pendientes.
pub trait LibraryStore: Send + Sync {
    /// Añadir un título presente conserva su posición y los datos guardados.
    ///
    /// # Errors
    ///
    /// [`LibraryError::Storage`] si falla el almacenamiento.
    fn add(
        &self,
        profile: ProfileId,
        list: LibraryList,
        title: &SavedTitle,
    ) -> Result<(), LibraryError>;

    /// Quitar un título ausente deja la lista como está.
    ///
    /// # Errors
    ///
    /// [`LibraryError::Storage`] si falla el almacenamiento.
    fn remove(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<(), LibraryError>;

    /// Si el título está en la lista del perfil.
    ///
    /// # Errors
    ///
    /// [`LibraryError::Storage`] si falla el almacenamiento.
    fn contains(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<bool, LibraryError>;

    /// Títulos del perfil y de la lista, del primero al último añadido.
    ///
    /// # Errors
    ///
    /// [`LibraryError::Storage`] si falla el almacenamiento.
    fn list(&self, profile: ProfileId, list: LibraryList) -> Result<Vec<SavedTitle>, LibraryError>;
}

/// Caso de uso de favoritos y pendientes (HU-24).
#[derive(Clone)]
pub struct ManageLibrary(Arc<dyn LibraryStore>);

impl ManageLibrary {
    /// Crea el caso de uso sobre `store`.
    pub fn new(store: Arc<dyn LibraryStore>) -> Self {
        Self(store)
    }

    /// Añade `title` a la lista. Si ya estaba, conserva su posición.
    ///
    /// # Errors
    ///
    /// [`LibraryError::Storage`] si falla el almacenamiento.
    pub fn add(
        &self,
        profile: ProfileId,
        list: LibraryList,
        title: &Title,
    ) -> Result<(), LibraryError> {
        self.0.add(profile, list, &SavedTitle::from(title))
    }

    /// Quita el título de la lista. Si no estaba, no cambia nada.
    ///
    /// # Errors
    ///
    /// [`LibraryError::Storage`] si falla el almacenamiento.
    pub fn remove(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<(), LibraryError> {
        self.0.remove(profile, list, kind, id)
    }

    /// Si el título está en la lista.
    ///
    /// # Errors
    ///
    /// [`LibraryError::Storage`] si falla el almacenamiento.
    pub fn contains(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<bool, LibraryError> {
        self.0.contains(profile, list, kind, id)
    }

    /// Títulos de la lista, del primero al último añadido.
    ///
    /// # Errors
    ///
    /// [`LibraryError::Storage`] si falla el almacenamiento.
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
