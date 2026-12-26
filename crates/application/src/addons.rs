//! Gestión de addons instalados (HU-02): puertos y caso de uso.

use domain::Addon;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

/// Addons que se importan de un archivo como máximo, y los que se consultan a la vez.
const MAX_IMPORT: usize = 100;
const AT_ONCE: usize = 8;

/// Aviso que se muestra antes de agregar un addon (RF-12.1, CA-02.7).
pub const ADDON_WARNING: &str = "Los addons los hacen terceros y no están asociados a vttvBox. Pueden ser peligrosos: instala solo los que conozcas, bajo tu responsabilidad.";

/// Error de la gestión de addons, sin detalles del adaptador concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AddonError {
    /// Se intentó instalar sin haber aceptado `ADDON_WARNING`.
    #[error("hay que aceptar el aviso antes de agregar un addon")]
    WarningNotAccepted,
    /// La dirección responde, pero no con un manifiesto válido. Lleva el motivo.
    #[error("la dirección no corresponde a un addon: {0}")]
    NotAnAddon(String),
    /// El addon no responde o falla la red. Lleva el motivo.
    #[error("no se pudo contactar al addon: {0}")]
    Unavailable(String),
    /// Falló el almacenamiento del dispositivo. Lleva el motivo.
    #[error("no se pudo leer o guardar la lista de addons: {0}")]
    Storage(String),
    /// La dirección está mal escrita o usa un esquema que no se admite. Lleva el motivo.
    #[error("dirección de addon no válida: {0}")]
    InvalidAddress(String),
    /// La base de datos la creó una versión posterior de la aplicación. Lleva la versión de su
    /// esquema.
    #[error("versión de base de datos más nueva: {0}")]
    NewerDatabase(i32),
    /// El archivo importado no se entiende o está vacío. Lleva el motivo.
    #[error("el archivo no es una lista de addons: {0}")]
    InvalidFile(String),
    /// El archivo importado supera el tope de lectura.
    #[error("el archivo de addons es demasiado grande")]
    FileTooBig,
    /// El archivo importado trae más addons de los que se importan de una vez.
    #[error("el archivo trae demasiados addons")]
    TooManyAddons,
}

/// Puerto del protocolo de addons: lee el manifiesto de una dirección (AD-12).
pub trait AddonSource: Send + Sync {
    /// Pide el manifiesto de `manifest_url` y devuelve el addon que describe, sin instalarlo.
    ///
    /// # Errors
    ///
    /// [`AddonError::InvalidAddress`] si la dirección no sirve, [`AddonError::Unavailable`] si no
    /// responde y [`AddonError::NotAnAddon`] si lo que responde no es un manifiesto.
    fn fetch(&self, manifest_url: &str) -> Result<Addon, AddonError>;
}

/// Puerto de almacenamiento local de los addons instalados.
pub trait AddonStore: Send + Sync {
    /// Addons instalados, en el orden en que se agregaron.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si falla el almacenamiento.
    fn list(&self) -> Result<Vec<Addon>, AddonError>;
    /// Guarda el addon; si ya existe uno con la misma dirección, lo reemplaza.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si falla el almacenamiento.
    fn save(&self, addon: &Addon) -> Result<(), AddonError>;
    /// Quita el addon con esa dirección de manifiesto.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si falla el almacenamiento.
    fn remove(&self, manifest_url: &str) -> Result<(), AddonError>;
    /// Si alguna vez se aceptó `ADDON_WARNING` en este dispositivo (CA-76.4).
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si falla el almacenamiento.
    fn warning_accepted(&self) -> Result<bool, AddonError>;
    /// Recuerda que se aceptó `ADDON_WARNING`.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si falla el almacenamiento.
    fn accept_warning(&self) -> Result<(), AddonError>;
}

/// Un addon anotado en un archivo. Es un dato externo: solo se instala si su manifiesto responde.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonLink {
    /// Nombre con el que se guardó.
    pub name: String,
    /// Dirección de su manifiesto. Puede llevar claves: no se registra.
    pub manifest_url: String,
}

/// Puerto del archivo con la lista de addons que se exporta e importa (HU-67).
pub trait AddonFile: Send + Sync {
    /// Lee los addons anotados en `path`.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si no se puede leer el archivo y [`AddonError::InvalidFile`] si su
    /// contenido no es una lista de addons.
    fn read(&self, path: &Path) -> Result<Vec<AddonLink>, AddonError>;
    /// Escribe `addons` en `path`.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si no se puede escribir el archivo.
    fn write(&self, path: &Path, addons: &[Addon]) -> Result<(), AddonError>;
}

/// Lo que pasó con cada addon del archivo importado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// Lista instalada resultante.
    pub addons: Vec<Addon>,
    /// Cuántos se instalaron ahora.
    pub added: usize,
    /// Ya estaban instalados: no se tocan.
    pub kept: usize,
    /// Nombres, según el archivo, de los que no se pudieron instalar.
    pub failed: Vec<String>,
}

/// Caso de uso de HU-02: ver, agregar y quitar addons.
#[derive(Clone)]
pub struct ManageAddons {
    source: Arc<dyn AddonSource>,
    store: Arc<dyn AddonStore>,
    file: Option<Arc<dyn AddonFile>>,
}

impl ManageAddons {
    /// Crea el caso de uso, que lee manifiestos de `source` y guarda los addons en `store`. Sin
    /// `with_file` no puede exportar ni importar.
    pub fn new(source: Arc<dyn AddonSource>, store: Arc<dyn AddonStore>) -> Self {
        Self {
            source,
            store,
            file: None,
        }
    }

    /// Permite exportar e importar la lista mediante `file`.
    pub fn with_file(mut self, file: Arc<dyn AddonFile>) -> Self {
        self.file = Some(file);
        self
    }

    fn file(&self) -> Result<&dyn AddonFile, AddonError> {
        let missing = || AddonError::Storage("sin adaptador de archivos".into());
        self.file.as_deref().ok_or_else(missing)
    }

    /// Addons instalados, en el orden en que se agregaron.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si falla el almacenamiento.
    pub fn list(&self) -> Result<Vec<Addon>, AddonError> {
        self.store.list()
    }

    /// Si ya no hay que pedir que se acepte `ADDON_WARNING`. Tener addons cuenta: instalarlos
    /// ya lo exigía. Sin poder leerlo, se pide.
    pub fn warning_accepted(&self) -> bool {
        self.store.warning_accepted().unwrap_or(false)
            || self.store.list().is_ok_and(|addons| !addons.is_empty())
    }

    /// Recuerda la aceptación de ahora o exige una anterior.
    fn consent(&self, accepted_now: bool) -> Result<(), AddonError> {
        if accepted_now {
            self.store.accept_warning()
        } else if self.warning_accepted() {
            Ok(())
        } else {
            Err(AddonError::WarningNotAccepted)
        }
    }

    /// Agrega el addon solo si el usuario aceptó el aviso (RF-12.1) y su manifiesto es
    /// válido. Devuelve la lista resultante. Si falla, la lista guardada no cambia.
    ///
    /// # Errors
    ///
    /// [`AddonError::WarningNotAccepted`] si nunca se aceptó el aviso, los de
    /// [`AddonSource::fetch`] si el manifiesto no vale y [`AddonError::Storage`] si no se puede
    /// guardar.
    pub fn add(
        &self,
        manifest_url: &str,
        warning_accepted: bool,
    ) -> Result<Vec<Addon>, AddonError> {
        self.consent(warning_accepted)?;
        let addon = self.source.fetch(manifest_url.trim())?;
        self.store.save(&addon)?;
        self.store.list()
    }

    /// Quita el addon y devuelve la lista resultante.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si falla el almacenamiento.
    pub fn remove(&self, manifest_url: &str) -> Result<Vec<Addon>, AddonError> {
        self.store.remove(manifest_url)?;
        self.store.list()
    }

    /// Escribe los addons instalados en `path` y devuelve cuántos son.
    ///
    /// # Errors
    ///
    /// [`AddonError::Storage`] si no se puede leer la lista o escribir el archivo.
    pub fn export(&self, path: &Path) -> Result<usize, AddonError> {
        let addons = self.store.list()?;
        self.file()?.write(path, &addons)?;
        Ok(addons.len())
    }

    /// Instala los addons de `path` que falten, en su orden y con las mismas comprobaciones que
    /// `add`. El que falla no impide los demás.
    ///
    /// # Errors
    ///
    /// [`AddonError::WarningNotAccepted`] si nunca se aceptó el aviso, [`AddonError::InvalidFile`]
    /// si el archivo no es una lista de addons o está vacío, [`AddonError::FileTooBig`] si pesa
    /// demasiado, [`AddonError::TooManyAddons`] si trae más de 100 y [`AddonError::Storage`] si
    /// falla el almacenamiento.
    pub fn import(&self, path: &Path, warning_accepted: bool) -> Result<Imported, AddonError> {
        self.consent(warning_accepted)?;
        let mut links = self.file()?.read(path)?;
        if links.is_empty() {
            return Err(AddonError::InvalidFile("no tiene ningún addon".into()));
        }
        if links.len() > MAX_IMPORT {
            return Err(AddonError::TooManyAddons);
        }
        let mut known: HashSet<String> = (self.store.list()?.into_iter())
            .map(|addon| addon.manifest_url)
            .collect();
        let total = links.len();
        links.retain(|link| known.insert(link.manifest_url.trim().to_owned()));
        let kept = total - links.len();
        let (mut added, mut failed) = (0, Vec::new());
        for group in links.chunks(AT_ONCE) {
            let results: Vec<_> = std::thread::scope(|scope| {
                let fetch = |link: &AddonLink| self.source.fetch(link.manifest_url.trim());
                let asked: Vec<_> = (group.iter())
                    .map(|link| scope.spawn(move || fetch(link)))
                    .collect();
                asked.into_iter().map(|asked| asked.join()).collect()
            });
            for (link, result) in group.iter().zip(results) {
                match result {
                    Ok(Ok(addon)) => {
                        self.store.save(&addon)?;
                        added += 1;
                    }
                    // Recortado: el nombre lo pone el archivo.
                    _ => failed.push(link.name.trim().chars().take(60).collect()),
                }
            }
        }
        Ok(Imported {
            addons: self.store.list()?,
            added,
            kept,
            failed,
        })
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
    struct MemoryStore(Mutex<Vec<Addon>>, Mutex<bool>);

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
        fn warning_accepted(&self) -> Result<bool, AddonError> {
            Ok(*self.1.lock().unwrap())
        }
        fn accept_warning(&self) -> Result<(), AddonError> {
            *self.1.lock().unwrap() = true;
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

    /// CA-76.4: se acepta una vez, también quien ya tenía addons antes de que se recordara.
    #[test]
    fn the_warning_is_accepted_only_once() {
        let (manage, _) = service(Ok(addon("Prueba")));
        assert!(!manage.warning_accepted());
        manage.add(URL, true).unwrap();
        manage.remove(URL).unwrap();
        assert!(manage.warning_accepted());
        assert_eq!(manage.add(URL, false).unwrap().len(), 1);

        let (manage, store) = service(Ok(addon("Prueba")));
        store.save(&addon("De antes")).unwrap();
        assert!(manage.warning_accepted());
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

    /// Un archivo en memoria: `read` devuelve lo último escrito.
    #[derive(Default)]
    struct MemoryFile(Mutex<Vec<AddonLink>>);

    impl AddonFile for MemoryFile {
        fn read(&self, _: &Path) -> Result<Vec<AddonLink>, AddonError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn write(&self, _: &Path, addons: &[Addon]) -> Result<(), AddonError> {
            let links = addons.iter().map(|a| link(&a.name, &a.manifest_url));
            *self.0.lock().unwrap() = links.collect();
            Ok(())
        }
    }

    fn link(name: &str, url: &str) -> AddonLink {
        AddonLink {
            name: name.into(),
            manifest_url: url.into(),
        }
    }

    /// Responde a todo menos a las direcciones con «caido».
    struct Partial;

    impl AddonSource for Partial {
        fn fetch(&self, url: &str) -> Result<Addon, AddonError> {
            if url.contains("caido") {
                return Err(AddonError::Unavailable("x".into()));
            }
            Ok(Addon {
                manifest_url: url.into(),
                ..addon(url)
            })
        }
    }

    #[test]
    fn an_exported_list_is_imported_in_order_without_touching_what_is_installed() {
        let (file, path) = (Arc::new(MemoryFile::default()), Path::new("x.json"));
        let new = || {
            ManageAddons::new(Arc::new(Partial), Arc::new(MemoryStore::default()))
                .with_file(file.clone())
        };
        let from = new();
        // Más de un grupo de consultas.
        for n in 0..AT_ONCE + 2 {
            from.add(&format!("a{n}"), true).unwrap();
        }
        assert_eq!(from.export(path), Ok(AT_ONCE + 2));
        let mut links = file.0.lock().unwrap();
        links.insert(1, link("Caído", "caido"));
        links.push(link("Repetido", " a3 "));
        drop(links);

        let to = new();
        to.add("a3", true).unwrap();
        assert_eq!(
            new().import(path, false),
            Err(AddonError::WarningNotAccepted)
        );
        assert_eq!(to.list().unwrap().len(), 1);
        let done = to.import(path, true).unwrap();
        assert_eq!((done.added, done.kept), (AT_ONCE + 1, 2));
        assert_eq!(done.failed, ["Caído"]);
        let urls: Vec<_> = done.addons.iter().map(|a| &a.manifest_url[..]).collect();
        assert_eq!(urls[..4], ["a3", "a0", "a1", "a2"]);
        assert_eq!(done.addons, to.list().unwrap());
    }

    #[test]
    fn an_empty_or_huge_list_is_rejected_without_asking_anyone() {
        for len in [0, MAX_IMPORT + 1] {
            let expected = |error: &AddonError| match len {
                0 => matches!(error, AddonError::InvalidFile(_)),
                _ => *error == AddonError::TooManyAddons,
            };
            let links = (0..len).map(|n| link("A", &format!("a{n}"))).collect();
            let file = MemoryFile(Mutex::new(links));
            let manage = ManageAddons::new(Arc::new(Partial), Arc::new(MemoryStore::default()))
                .with_file(Arc::new(file));
            let result = manage.import(Path::new("x"), true);
            assert!(matches!(&result, Err(error) if expected(error)), "{len}");
            assert!(manage.list().unwrap().is_empty());
        }
    }

    #[test]
    fn warning_names_the_three_points_of_rf_12_1() {
        assert!(ADDON_WARNING.contains("no están asociados"));
        assert!(ADDON_WARNING.contains("peligrosos"));
        assert!(ADDON_WARNING.contains("responsabilidad"));
    }
}
