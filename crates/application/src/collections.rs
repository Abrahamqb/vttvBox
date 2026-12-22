//! Colecciones de títulos de un perfil local (HU-26).

use crate::SavedTitle;
use domain::{ProfileId, ProfileNameError, Title, TitleKind, validate_profile_name};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub id: CollectionId,
    pub name: String,
    pub title_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CollectionError {
    #[error("el nombre de la colección está vacío")]
    EmptyName,
    #[error("el nombre de la colección contiene caracteres de control")]
    InvalidName,
    #[error(
        "el nombre de la colección admite hasta {} caracteres",
        domain::NAME_MAX_CHARS
    )]
    NameTooLong,
    #[error("ya existe una colección con ese nombre en el perfil")]
    DuplicateName,
    #[error("la colección no existe en el perfil")]
    NotFound,
    #[error("no se pudo leer o guardar la colección: {0}")]
    Storage(String),
}

impl From<ProfileNameError> for CollectionError {
    fn from(error: ProfileNameError) -> Self {
        match error {
            ProfileNameError::Empty => Self::EmptyName,
            ProfileNameError::ControlCharacter => Self::InvalidName,
            ProfileNameError::TooLong => Self::NameTooLong,
        }
    }
}

/// El almacén recibe nombres validados y garantiza su unicidad dentro del perfil.
pub trait CollectionStore: Send + Sync {
    fn create(&self, profile: ProfileId, name: &str) -> Result<CollectionId, CollectionError>;
    fn rename(
        &self,
        profile: ProfileId,
        id: CollectionId,
        name: &str,
    ) -> Result<(), CollectionError>;
    fn delete(&self, profile: ProfileId, id: CollectionId) -> Result<(), CollectionError>;

    /// Colecciones del perfil en orden de creación.
    fn list(&self, profile: ProfileId) -> Result<Vec<Collection>, CollectionError>;

    /// Repetir el alta conserva la tarjeta y su posición original.
    fn add_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        title: &SavedTitle,
    ) -> Result<(), CollectionError>;

    /// Quitar un título ausente deja la colección como está.
    fn remove_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        kind: TitleKind,
        title_id: u64,
    ) -> Result<(), CollectionError>;

    /// Títulos del primero al último añadido.
    fn list_titles(
        &self,
        profile: ProfileId,
        id: CollectionId,
    ) -> Result<Vec<SavedTitle>, CollectionError>;
}

#[derive(Clone)]
pub struct ManageCollections(Arc<dyn CollectionStore>);

impl ManageCollections {
    pub fn new(store: Arc<dyn CollectionStore>) -> Self {
        Self(store)
    }

    pub fn create(&self, profile: ProfileId, name: &str) -> Result<CollectionId, CollectionError> {
        self.0.create(profile, validate_profile_name(name)?)
    }

    pub fn rename(
        &self,
        profile: ProfileId,
        id: CollectionId,
        name: &str,
    ) -> Result<(), CollectionError> {
        self.0.rename(profile, id, validate_profile_name(name)?)
    }

    pub fn delete(&self, profile: ProfileId, id: CollectionId) -> Result<(), CollectionError> {
        self.0.delete(profile, id)
    }

    pub fn list(&self, profile: ProfileId) -> Result<Vec<Collection>, CollectionError> {
        self.0.list(profile)
    }

    pub fn add_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        title: &Title,
    ) -> Result<(), CollectionError> {
        self.0.add_title(profile, id, &SavedTitle::from(title))
    }

    pub fn remove_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        kind: TitleKind,
        title_id: u64,
    ) -> Result<(), CollectionError> {
        self.0.remove_title(profile, id, kind, title_id)
    }

    pub fn list_titles(
        &self,
        profile: ProfileId,
        id: CollectionId,
    ) -> Result<Vec<SavedTitle>, CollectionError> {
        self.0.list_titles(profile, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StoreDouble;

    const PROFILE: ProfileId = ProfileId(7);
    const COLLECTION: CollectionId = CollectionId(9);

    impl CollectionStore for StoreDouble {
        fn create(&self, profile: ProfileId, name: &str) -> Result<CollectionId, CollectionError> {
            assert_eq!((profile, name), (PROFILE, "Estrenos"));
            Ok(COLLECTION)
        }

        fn rename(
            &self,
            profile: ProfileId,
            id: CollectionId,
            name: &str,
        ) -> Result<(), CollectionError> {
            assert_eq!((profile, id, name), (PROFILE, COLLECTION, "Clásicos"));
            Err(CollectionError::DuplicateName)
        }

        fn delete(&self, profile: ProfileId, id: CollectionId) -> Result<(), CollectionError> {
            assert_eq!((profile, id), (PROFILE, COLLECTION));
            Ok(())
        }

        fn list(&self, profile: ProfileId) -> Result<Vec<Collection>, CollectionError> {
            assert_eq!(profile, PROFILE);
            Ok(vec![Collection {
                id: COLLECTION,
                name: "Estrenos".into(),
                title_count: 1,
            }])
        }

        fn add_title(
            &self,
            profile: ProfileId,
            id: CollectionId,
            title: &SavedTitle,
        ) -> Result<(), CollectionError> {
            assert_eq!((profile, id, title), (PROFILE, COLLECTION, &card()));
            Ok(())
        }

        fn remove_title(
            &self,
            profile: ProfileId,
            id: CollectionId,
            kind: TitleKind,
            title_id: u64,
        ) -> Result<(), CollectionError> {
            assert_eq!(
                (profile, id, kind, title_id),
                (PROFILE, COLLECTION, TitleKind::Movie, 42)
            );
            Ok(())
        }

        fn list_titles(
            &self,
            profile: ProfileId,
            id: CollectionId,
        ) -> Result<Vec<SavedTitle>, CollectionError> {
            assert_eq!((profile, id), (PROFILE, COLLECTION));
            Ok(vec![card()])
        }
    }

    fn card() -> SavedTitle {
        SavedTitle {
            kind: TitleKind::Movie,
            id: 42,
            name: "Película".into(),
            poster: Some("https://example.com/poster.jpg".into()),
        }
    }

    #[test]
    fn validates_names_and_passes_the_profile_and_card_to_the_store() {
        let manage = ManageCollections::new(Arc::new(StoreDouble));
        for (name, error) in [
            ("   ", CollectionError::EmptyName),
            ("A\nB", CollectionError::InvalidName),
            ("abcdefghijklmnopqrstuvwxy", CollectionError::NameTooLong),
        ] {
            assert_eq!(manage.create(PROFILE, name), Err(error.clone()));
            assert_eq!(manage.rename(PROFILE, COLLECTION, name), Err(error));
        }
        assert_eq!(manage.create(PROFILE, "  Estrenos ").unwrap(), COLLECTION);
        assert_eq!(
            manage.rename(PROFILE, COLLECTION, " Clásicos "),
            Err(CollectionError::DuplicateName)
        );
        let saved = card();
        let title = Title {
            original_language: None,
            kind: saved.kind,
            id: saved.id,
            name: saved.name.clone(),
            poster: saved.poster.clone(),
            year: Some(2026),
            synopsis: "Sinopsis".into(),
        };
        manage.add_title(PROFILE, COLLECTION, &title).unwrap();
        assert_eq!(manage.list(PROFILE).unwrap()[0].title_count, 1);
        assert_eq!(manage.list_titles(PROFILE, COLLECTION).unwrap(), [saved]);
        manage
            .remove_title(PROFILE, COLLECTION, title.kind, title.id)
            .unwrap();
        manage.delete(PROFILE, COLLECTION).unwrap();
    }
}
