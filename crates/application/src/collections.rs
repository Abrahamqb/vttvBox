//! Colecciones de títulos de un perfil local (HU-26).

use crate::SavedTitle;
use domain::{ProfileId, ProfileNameError, Title, TitleKind, validate_profile_name};
use std::sync::Arc;

/// Identificador local de una colección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionId(pub i64);

/// Colección de títulos que crea un perfil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    /// Identificador con que se guarda.
    pub id: CollectionId,
    /// Nombre visible, único dentro del perfil.
    pub name: String,
    /// Cuántos títulos contiene.
    pub title_count: u64,
}

/// Error de la gestión de colecciones.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CollectionError {
    /// El nombre está vacío o solo tiene espacios.
    #[error("el nombre de la colección está vacío")]
    EmptyName,
    /// El nombre contiene caracteres de control.
    #[error("el nombre de la colección contiene caracteres de control")]
    InvalidName,
    /// El nombre pasa de `domain::NAME_MAX_CHARS` caracteres.
    #[error(
        "el nombre de la colección admite hasta {} caracteres",
        domain::NAME_MAX_CHARS
    )]
    NameTooLong,
    /// El perfil ya tiene otra colección con ese nombre.
    #[error("ya existe una colección con ese nombre en el perfil")]
    DuplicateName,
    /// El perfil no tiene esa colección.
    #[error("la colección no existe en el perfil")]
    NotFound,
    /// Falló el almacenamiento del dispositivo. Lleva el motivo.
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
    /// Crea una colección vacía y devuelve su identificador.
    ///
    /// # Errors
    ///
    /// [`CollectionError::DuplicateName`] si el nombre ya existe y [`CollectionError::Storage`] si
    /// falla el almacenamiento.
    fn create(&self, profile: ProfileId, name: &str) -> Result<CollectionId, CollectionError>;
    /// Cambia el nombre de la colección `id`.
    ///
    /// # Errors
    ///
    /// [`CollectionError::NotFound`] si el perfil no la tiene, [`CollectionError::DuplicateName`]
    /// si el nombre ya existe y [`CollectionError::Storage`] si falla el almacenamiento.
    fn rename(
        &self,
        profile: ProfileId,
        id: CollectionId,
        name: &str,
    ) -> Result<(), CollectionError>;
    /// Borra la colección `id` con su lista de títulos.
    ///
    /// # Errors
    ///
    /// [`CollectionError::NotFound`] si el perfil no la tiene y [`CollectionError::Storage`] si
    /// falla el almacenamiento.
    fn delete(&self, profile: ProfileId, id: CollectionId) -> Result<(), CollectionError>;

    /// Colecciones del perfil en orden de creación.
    ///
    /// # Errors
    ///
    /// [`CollectionError::Storage`] si falla el almacenamiento.
    fn list(&self, profile: ProfileId) -> Result<Vec<Collection>, CollectionError>;

    /// Repetir el alta conserva la tarjeta y su posición original.
    ///
    /// # Errors
    ///
    /// [`CollectionError::NotFound`] si el perfil no tiene la colección y
    /// [`CollectionError::Storage`] si falla el almacenamiento.
    fn add_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        title: &SavedTitle,
    ) -> Result<(), CollectionError>;

    /// Quitar un título ausente deja la colección como está.
    ///
    /// # Errors
    ///
    /// [`CollectionError::Storage`] si falla el almacenamiento.
    fn remove_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        kind: TitleKind,
        title_id: u64,
    ) -> Result<(), CollectionError>;

    /// Títulos del primero al último añadido.
    ///
    /// # Errors
    ///
    /// [`CollectionError::Storage`] si falla el almacenamiento.
    fn list_titles(
        &self,
        profile: ProfileId,
        id: CollectionId,
    ) -> Result<Vec<SavedTitle>, CollectionError>;
}

/// Caso de uso de las colecciones de un perfil. Valida los nombres antes de guardarlos.
#[derive(Clone)]
pub struct ManageCollections(Arc<dyn CollectionStore>);

impl ManageCollections {
    /// Crea el caso de uso sobre `store`.
    pub fn new(store: Arc<dyn CollectionStore>) -> Self {
        Self(store)
    }

    /// Crea una colección vacía, con el nombre sin espacios exteriores, y devuelve su
    /// identificador.
    ///
    /// # Errors
    ///
    /// [`CollectionError::EmptyName`], [`CollectionError::InvalidName`] o
    /// [`CollectionError::NameTooLong`] si el nombre no vale, y los de [`CollectionStore::create`].
    pub fn create(&self, profile: ProfileId, name: &str) -> Result<CollectionId, CollectionError> {
        self.0.create(profile, validate_profile_name(name)?)
    }

    /// Cambia el nombre de la colección `id`.
    ///
    /// # Errors
    ///
    /// [`CollectionError::EmptyName`], [`CollectionError::InvalidName`] o
    /// [`CollectionError::NameTooLong`] si el nombre no vale, y los de [`CollectionStore::rename`].
    pub fn rename(
        &self,
        profile: ProfileId,
        id: CollectionId,
        name: &str,
    ) -> Result<(), CollectionError> {
        self.0.rename(profile, id, validate_profile_name(name)?)
    }

    /// Borra la colección `id` con su lista de títulos.
    ///
    /// # Errors
    ///
    /// Los de [`CollectionStore::delete`].
    pub fn delete(&self, profile: ProfileId, id: CollectionId) -> Result<(), CollectionError> {
        self.0.delete(profile, id)
    }

    /// Colecciones del perfil, en orden de creación.
    ///
    /// # Errors
    ///
    /// [`CollectionError::Storage`] si falla el almacenamiento.
    pub fn list(&self, profile: ProfileId) -> Result<Vec<Collection>, CollectionError> {
        self.0.list(profile)
    }

    /// Añade `title` a la colección `id`. Si ya estaba, no cambia nada.
    ///
    /// # Errors
    ///
    /// Los de [`CollectionStore::add_title`].
    pub fn add_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        title: &Title,
    ) -> Result<(), CollectionError> {
        self.0.add_title(profile, id, &SavedTitle::from(title))
    }

    /// Quita un título de la colección `id`. Si no estaba, no cambia nada.
    ///
    /// # Errors
    ///
    /// Los de [`CollectionStore::remove_title`].
    pub fn remove_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        kind: TitleKind,
        title_id: u64,
    ) -> Result<(), CollectionError> {
        self.0.remove_title(profile, id, kind, title_id)
    }

    /// Títulos de la colección `id`, del primero al último añadido.
    ///
    /// # Errors
    ///
    /// Los de [`CollectionStore::list_titles`].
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
