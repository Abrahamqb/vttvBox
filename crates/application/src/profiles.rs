//! Gestión de perfiles locales (HU-23).

use domain::{Profile, ProfileId, ProfileNameError, validate_profile_name};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    #[error("el nombre del perfil está vacío")]
    EmptyName,
    #[error("el nombre del perfil contiene caracteres de control")]
    InvalidName,
    #[error("el nombre del perfil admite hasta 24 caracteres")]
    NameTooLong,
    #[error("ya existe un perfil con ese nombre")]
    DuplicateName,
    #[error("el perfil no existe")]
    NotFound,
    #[error("no se pudo leer o guardar el perfil: {0}")]
    Storage(String),
}

impl From<ProfileNameError> for ProfileError {
    fn from(error: ProfileNameError) -> Self {
        match error {
            ProfileNameError::Empty => Self::EmptyName,
            ProfileNameError::ControlCharacter => Self::InvalidName,
            ProfileNameError::TooLong => Self::NameTooLong,
        }
    }
}

/// Los nombres llegan validados. El almacén garantiza su unicidad sin distinguir mayúsculas.
pub trait ProfileStore: Send + Sync {
    /// Perfiles en orden de creación.
    fn list(&self) -> Result<Vec<Profile>, ProfileError>;
    fn insert(&self, name: &str) -> Result<Profile, ProfileError>;
    fn rename(&self, id: ProfileId, name: &str) -> Result<Profile, ProfileError>;
    /// Elimina el perfil y sus datos asociados.
    fn delete(&self, id: ProfileId) -> Result<(), ProfileError>;
    fn get(&self, id: ProfileId) -> Result<Option<Profile>, ProfileError>;
}

#[derive(Clone)]
pub struct ManageProfiles(Arc<dyn ProfileStore>);

impl ManageProfiles {
    pub fn new(store: Arc<dyn ProfileStore>) -> Self {
        Self(store)
    }

    pub fn create(&self, name: &str) -> Result<Profile, ProfileError> {
        self.0.insert(validate_profile_name(name)?)
    }

    pub fn rename(&self, id: ProfileId, name: &str) -> Result<Profile, ProfileError> {
        self.0.rename(id, validate_profile_name(name)?)
    }

    pub fn delete(&self, id: ProfileId) -> Result<(), ProfileError> {
        self.0.delete(id)
    }

    /// Devuelve el perfil existente. El llamador conserva la selección en memoria.
    pub fn choose(&self, id: ProfileId) -> Result<Profile, ProfileError> {
        self.0.get(id)?.ok_or(ProfileError::NotFound)
    }

    pub fn list(&self) -> Result<Vec<Profile>, ProfileError> {
        self.0.list()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard};

    #[derive(Default)]
    struct Profiles {
        entries: Vec<Profile>,
        last_id: i64,
    }

    #[derive(Default)]
    struct MemoryStore {
        profiles: Mutex<Profiles>,
        error: Option<ProfileError>,
    }

    impl MemoryStore {
        fn profiles(&self) -> Result<MutexGuard<'_, Profiles>, ProfileError> {
            match &self.error {
                Some(error) => Err(error.clone()),
                None => Ok(self.profiles.lock().unwrap()),
            }
        }
    }

    impl ProfileStore for MemoryStore {
        fn list(&self) -> Result<Vec<Profile>, ProfileError> {
            Ok(self.profiles()?.entries.clone())
        }

        fn insert(&self, name: &str) -> Result<Profile, ProfileError> {
            let mut profiles = self.profiles()?;
            if profiles
                .entries
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case(name))
            {
                return Err(ProfileError::DuplicateName);
            }
            profiles.last_id += 1;
            let profile = Profile {
                id: ProfileId(profiles.last_id),
                name: name.into(),
            };
            profiles.entries.push(profile.clone());
            Ok(profile)
        }

        fn rename(&self, id: ProfileId, name: &str) -> Result<Profile, ProfileError> {
            let mut profiles = self.profiles()?;
            if profiles
                .entries
                .iter()
                .any(|p| p.id != id && p.name.eq_ignore_ascii_case(name))
            {
                return Err(ProfileError::DuplicateName);
            }
            let profile = profiles
                .entries
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or(ProfileError::NotFound)?;
            profile.name = name.into();
            Ok(profile.clone())
        }

        fn delete(&self, id: ProfileId) -> Result<(), ProfileError> {
            let mut profiles = self.profiles()?;
            let index = profiles
                .entries
                .iter()
                .position(|p| p.id == id)
                .ok_or(ProfileError::NotFound)?;
            profiles.entries.remove(index);
            Ok(())
        }

        fn get(&self, id: ProfileId) -> Result<Option<Profile>, ProfileError> {
            Ok(self
                .profiles()?
                .entries
                .iter()
                .find(|p| p.id == id)
                .cloned())
        }
    }

    #[test]
    fn manages_profiles_in_creation_order_and_leaves_empty_list_after_last_delete() {
        let manage = ManageProfiles::new(Arc::new(MemoryStore::default()));
        assert!(manage.list().unwrap().is_empty());
        let ana = manage.create("  Ana ").unwrap();
        let luis = manage.create("Luis").unwrap();
        assert_eq!(ana.name, "Ana");
        assert_eq!(manage.choose(ana.id).unwrap(), ana);
        let renamed = manage.rename(ana.id, "  Zoé ").unwrap();
        assert_eq!(renamed.name, "Zoé");
        assert_eq!(renamed.id, ana.id);
        assert_eq!(manage.list().unwrap(), [renamed, luis.clone()]);
        manage.delete(ana.id).unwrap();
        assert_eq!(manage.choose(ana.id), Err(ProfileError::NotFound));
        assert_eq!(manage.rename(ana.id, "Ana"), Err(ProfileError::NotFound));
        assert_eq!(manage.delete(ana.id), Err(ProfileError::NotFound));
        manage.delete(luis.id).unwrap();
        assert!(manage.list().unwrap().is_empty());
    }

    #[test]
    fn rejects_case_variants_of_other_profiles() {
        let manage = ManageProfiles::new(Arc::new(MemoryStore::default()));
        let ana = manage.create("Ana").unwrap();
        let luis = manage.create("Luis").unwrap();
        assert_eq!(manage.create(" aNA "), Err(ProfileError::DuplicateName));
        assert_eq!(
            manage.rename(luis.id, "ANA"),
            Err(ProfileError::DuplicateName)
        );
        assert_eq!(manage.rename(ana.id, "ANA").unwrap().name, "ANA");
    }

    #[test]
    fn create_and_rename_validate_before_writing() {
        let manage = ManageProfiles::new(Arc::new(MemoryStore::default()));
        let ana = manage.create("Ana").unwrap();
        for (name, error) in [
            (" ", ProfileError::EmptyName),
            ("A\nB", ProfileError::InvalidName),
            ("abcdefghijklmnopqrstuvwxy", ProfileError::NameTooLong),
        ] {
            assert_eq!(manage.create(name), Err(error.clone()));
            assert_eq!(manage.rename(ana.id, name), Err(error));
        }
        assert_eq!(manage.list().unwrap(), [ana]);
    }

    #[test]
    fn propagates_storage_errors() {
        let error = ProfileError::Storage("sin acceso".into());
        let manage = ManageProfiles::new(Arc::new(MemoryStore {
            error: Some(error.clone()),
            ..MemoryStore::default()
        }));
        let id = ProfileId(1);
        assert_eq!(manage.create("Ana"), Err(error.clone()));
        assert_eq!(manage.rename(id, "Ana"), Err(error.clone()));
        assert_eq!(manage.choose(id), Err(error.clone()));
        assert_eq!(manage.list(), Err(error.clone()));
        assert_eq!(manage.delete(id), Err(error));
    }
}
