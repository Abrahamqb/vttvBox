//! Gestión de addons instalados (HU-02): puertos y caso de uso.

use domain::Addon;
use std::sync::Arc;

/// Aviso que se muestra antes de agregar un addon (RF-12.1, CA-02.7).
pub const ADDON_WARNING: &str = "Los addons los hacen terceros y no están asociados a vttvBox. Pueden ser peligrosos: instala solo los que conozcas, bajo tu responsabilidad.";

/// Error de la gestión de addons, sin detalles del adaptador concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AddonError {
    #[error("hay que aceptar el aviso antes de agregar un addon")]
    WarningNotAccepted,
    #[error("la dirección no corresponde a un addon: {0}")]
    NotAnAddon(String),
    #[error("no se pudo contactar al addon: {0}")]
    Unavailable(String),
    #[error("no se pudo leer o guardar la lista de addons: {0}")]
    Storage(String),
    #[error("dirección de addon no válida: {0}")]
    InvalidAddress(String),
    #[error("versión de base de datos más nueva: {0}")]
    NewerDatabase(i32),
}

/// Puerto del protocolo de addons: lee el manifiesto de una dirección (AD-12).
pub trait AddonSource: Send + Sync {
    fn fetch(&self, manifest_url: &str) -> Result<Addon, AddonError>;
}

/// Puerto de almacenamiento local de los addons instalados.
pub trait AddonStore: Send + Sync {
    /// Addons instalados, en el orden en que se agregaron.
    fn list(&self) -> Result<Vec<Addon>, AddonError>;
    /// Guarda el addon; si ya existe uno con la misma dirección, lo reemplaza.
    fn save(&self, addon: &Addon) -> Result<(), AddonError>;
    fn remove(&self, manifest_url: &str) -> Result<(), AddonError>;
}

/// Caso de uso de HU-02: ver, agregar y quitar addons.
#[derive(Clone)]
pub struct ManageAddons {
    source: Arc<dyn AddonSource>,
    store: Arc<dyn AddonStore>,
}

impl ManageAddons {
    pub fn new(source: Arc<dyn AddonSource>, store: Arc<dyn AddonStore>) -> Self {
        Self { source, store }
    }

    pub fn list(&self) -> Result<Vec<Addon>, AddonError> {
        self.store.list()
    }

    /// Agrega el addon solo si el usuario aceptó el aviso (RF-12.1) y su manifiesto es
    /// válido. Devuelve la lista resultante. Si falla, la lista guardada no cambia.
    pub fn add(
        &self,
        manifest_url: &str,
        warning_accepted: bool,
    ) -> Result<Vec<Addon>, AddonError> {
        if !warning_accepted {
            return Err(AddonError::WarningNotAccepted);
        }
        let addon = self.source.fetch(manifest_url.trim())?;
        self.store.save(&addon)?;
        self.store.list()
    }

    /// Quita el addon y devuelve la lista resultante.
    pub fn remove(&self, manifest_url: &str) -> Result<Vec<Addon>, AddonError> {
        self.store.remove(manifest_url)?;
        self.store.list()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct FakeSource(Result<Addon, AddonError>);

    impl AddonSource for FakeSource {
        fn fetch(&self, manifest_url: &str) -> Result<Addon, AddonError> {
            self.0.clone().map(|a| Addon {
                manifest_url: manifest_url.into(),
                ..a
            })
        }
    }

    #[derive(Default)]
    struct MemoryStore(Mutex<Vec<Addon>>);

    impl AddonStore for MemoryStore {
        fn list(&self) -> Result<Vec<Addon>, AddonError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, addon: &Addon) -> Result<(), AddonError> {
            let mut addons = self.0.lock().unwrap();
            addons.retain(|a| a.manifest_url != addon.manifest_url);
            addons.push(addon.clone());
            Ok(())
        }
        fn remove(&self, manifest_url: &str) -> Result<(), AddonError> {
            self.0
                .lock()
                .unwrap()
                .retain(|a| a.manifest_url != manifest_url);
            Ok(())
        }
    }

    const URL: &str = "http://127.0.0.1:1/manifest.json";

    fn addon(name: &str) -> Addon {
        Addon {
            manifest_url: String::new(),
            name: name.into(),
            version: Some("1.0.0".into()),
            resources: vec!["stream".into()],
            types: vec!["movie".into()],
        }
    }

    fn service(source: Result<Addon, AddonError>) -> (ManageAddons, Arc<MemoryStore>) {
        let store = Arc::new(MemoryStore::default());
        let manage = ManageAddons::new(Arc::new(FakeSource(source)), store.clone());
        (manage, store)
    }

    #[test]
    fn new_store_lists_no_addons() {
        assert!(service(Ok(addon("A"))).0.list().unwrap().is_empty());
    }

    #[test]
    fn add_with_accepted_warning_saves_the_addon() {
        let (manage, _) = service(Ok(addon("Prueba")));
        let list = manage.add(&format!("  {URL} "), true).unwrap();
        assert_eq!(
            list,
            [Addon {
                manifest_url: URL.into(),
                ..addon("Prueba")
            }]
        );
    }

    #[test]
    fn add_without_accepting_the_warning_changes_nothing() {
        let (manage, store) = service(Ok(addon("Prueba")));
        assert_eq!(manage.add(URL, false), Err(AddonError::WarningNotAccepted));
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn add_of_something_that_is_not_an_addon_changes_nothing() {
        let (manage, store) = service(Err(AddonError::NotAnAddon("x".into())));
        assert!(matches!(
            manage.add(URL, true),
            Err(AddonError::NotAnAddon(_))
        ));
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn adding_the_same_address_twice_keeps_one_entry() {
        let (manage, _) = service(Ok(addon("Prueba")));
        manage.add(URL, true).unwrap();
        assert_eq!(manage.add(URL, true).unwrap().len(), 1);
    }

    #[test]
    fn remove_deletes_the_addon() {
        let (manage, _) = service(Ok(addon("Prueba")));
        manage.add(URL, true).unwrap();
        assert!(manage.remove(URL).unwrap().is_empty());
    }

    #[test]
    fn warning_names_the_three_points_of_rf_12_1() {
        assert!(ADDON_WARNING.contains("no están asociados"));
        assert!(ADDON_WARNING.contains("peligrosos"));
        assert!(ADDON_WARNING.contains("responsabilidad"));
    }
}
