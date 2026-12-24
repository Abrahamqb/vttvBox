//! Dónde guarda la aplicación cada cosa: la única fuente de sus rutas (AD-141 a AD-143).

use crate::{SqliteStore, profiles};
use application::{Places, StorageError, StoragePlaces};
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Carpeta de la aplicación dentro de las del sistema.
pub(crate) const APP_DIR: &str = "vttvBox";
/// Archivo de la base de datos.
pub(crate) const DB_FILE: &str = "vttvbox.db";
/// Carpeta junto al ejecutable: si existe, la aplicación es portable.
const PORTABLE_DIR: &str = "vttvBox-datos";
/// Dentro de la carpeta portable: no usarla, aunque exista.
const OFF: &str = "no-portable";
/// Dentro de la carpeta portable: el próximo arranque trae los datos del otro sitio.
const BRING: &str = "traer-datos";
/// Subcarpeta que se crea en la carpeta elegida para lo descargado.
const DOWNLOADS_DIR: &str = "vttvBox-descargas";
/// Señala que esa subcarpeta la creó la aplicación. Sin él no se usa: su contenido se borra solo.
const OURS: &str = "vttvBox.txt";
const OURS_TEXT: &str =
    "vttvBox guarda aquí imágenes y vídeo temporal, y los borra solo. No guardes nada aquí.\n";
const IMAGES: &str = "images";
const TORRENTS: &str = "torrents";
/// Carpeta elegida para lo descargado, en la tabla de preferencias.
const DOWNLOADS_KEY: &str = "downloads_dir";

/// Las carpetas que ofrece el equipo. No crea ni lee nada hasta [`Locations::prepare`].
#[derive(Clone)]
pub struct Locations {
    data: Option<PathBuf>,
    cache: Option<PathBuf>,
    /// La carpeta portable, exista o no.
    portable: Option<PathBuf>,
}

/// Las carpetas que se usan en esta sesión.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    /// Carpeta de la base de datos.
    data: PathBuf,
    /// Carpeta por defecto de lo que se puede volver a descargar.
    cache: PathBuf,
    portable: bool,
}

impl Session {
    /// Archivo de la base de datos.
    pub fn database(&self) -> PathBuf {
        self.data.join(DB_FILE)
    }

    /// Carpeta del último Inicio.
    pub fn homes(&self) -> PathBuf {
        self.cache.clone()
    }

    /// Carpeta de los torrents si no se pudo leer la elegida.
    pub fn default_torrents(&self) -> PathBuf {
        self.cache.join(TORRENTS)
    }
}

impl Locations {
    /// Las de este equipo: `%LOCALAPPDATA%` en Windows, `~/Library` en macOS y las de XDG en el
    /// resto.
    pub fn detect() -> Self {
        let env = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let (data, cache) = system_dirs(std::env::consts::OS, env);
        // shortcut: dentro de un .app o de un AppImage no se puede escribir junto al ejecutable;
        // usar la carpeta que contiene el paquete cuando se publique alguno.
        let portable = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.join(PORTABLE_DIR)));
        Self {
            data,
            cache,
            portable,
        }
    }

    fn system(&self) -> Option<Session> {
        Some(Session {
            data: self.data.clone()?,
            cache: self.cache.clone()?,
            portable: false,
        })
    }

    fn beside(&self) -> Option<Session> {
        let dir = self.portable.clone()?;
        Some(Session {
            data: dir.clone(),
            cache: dir,
            portable: true,
        })
    }

    /// Si el próximo arranque será portable.
    fn portable_next(&self) -> bool {
        self.portable
            .as_ref()
            .is_some_and(|dir| dir.is_dir() && !dir.join(OFF).exists())
    }

    /// Decide las carpetas de esta sesión y termina el cambio que se hubiera pedido. Hay que
    /// llamarla antes de abrir la base de datos. `None` si el sistema no da ninguna.
    pub fn prepare(&self) -> Option<Session> {
        let (chosen, other) = if self.portable_next() {
            (self.beside(), self.system())
        } else {
            (self.system(), self.beside())
        };
        let mark = self.portable.as_ref().map(|dir| dir.join(BRING));
        let session = match (mark.filter(|mark| mark.exists()), chosen, other) {
            (Some(mark), Some(to), Some(from)) => {
                match bring(&from.database(), &to.database(), &mark) {
                    Ok(()) => to,
                    // Mejor los datos de siempre que ninguno; se reintenta al volver a abrir.
                    Err(error) => {
                        tracing::error!(%error, "no se pudieron traer los datos");
                        from
                    }
                }
            }
            (_, chosen, _) => chosen?,
        };
        if session.data != session.cache {
            split(&session);
        }
        Some(session)
    }
}

/// Carpeta de datos y carpeta de caché de la aplicación en el sistema `os`.
fn system_dirs(
    os: &str,
    env: impl Fn(&str) -> Option<PathBuf>,
) -> (Option<PathBuf>, Option<PathBuf>) {
    let home = |path: &str| env("HOME").map(|home| home.join(path));
    let (data, cache) = match os {
        "windows" => (env("LOCALAPPDATA"), env("LOCALAPPDATA")),
        "macos" => (home("Library/Application Support"), home("Library/Caches")),
        _ => (
            env("XDG_DATA_HOME").or_else(|| home(".local/share")),
            env("XDG_CACHE_HOME").or_else(|| home(".cache")),
        ),
    };
    let ours = |dir: Option<PathBuf>| dir.map(|dir| dir.join(APP_DIR));
    (ours(data), ours(cache))
}

/// Pasa a la caché lo que las versiones anteriores dejaban junto a los datos. Lo que no se pueda
/// mover se vuelve a descargar.
fn split(session: &Session) {
    for name in [IMAGES, TORRENTS, "home-cinemeta.json", "home-tmdb.json"] {
        let (old, new) = (session.data.join(name), session.cache.join(name));
        if old.exists() && !new.exists() && fs::create_dir_all(&session.cache).is_ok() {
            let _ = fs::rename(old, new);
        }
    }
}

/// Copia la base de datos `from` a `to` y quita `mark`. Lo que hubiera en `to` se conserva con
/// otro nombre. Si falla, `to` queda como estaba.
fn bring(from: &Path, to: &Path, mark: &Path) -> Result<(), StorageError> {
    if !from.exists() {
        return fs::remove_file(mark).map_err(failed);
    }
    let dir = to.parent().ok_or_else(|| failed("sin carpeta"))?;
    fs::create_dir_all(dir).map_err(failed)?;
    let partial = dir.join(format!("{DB_FILE}.tmp"));
    if partial.exists() {
        fs::remove_file(&partial).map_err(failed)?;
    }
    let target = partial
        .to_str()
        .ok_or_else(|| failed("la ruta no es texto"))?;
    // Una copia completa y coherente, aunque otra ventana tenga abiertos los datos.
    open(from)?
        .execute("VACUUM INTO ?1", [target])
        .map_err(failed)?;

    let mut aside = None;
    if to.exists() {
        // Un cierre a medias deja un diario que SQLite aplicaría a la base nueva.
        let journal = dir.join(format!("{DB_FILE}-journal"));
        if journal.exists() {
            open(to)?
                .query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
                .map_err(failed)?;
            if journal.exists() {
                return Err(failed("hay una escritura sin terminar"));
            }
        }
        let kept = (1..)
            .map(|n| dir.join(format!("vttvbox-anterior-{n}.db")))
            .find(|path| !path.exists())
            .ok_or_else(|| failed("sin nombre libre"))?;
        fs::rename(to, &kept).map_err(failed)?;
        aside = Some(kept);
    }
    let done = fs::rename(&partial, to).and_then(|()| fs::remove_file(mark));
    if let Err(error) = done {
        // Con la marca puesta, el próximo arranque volvería a copiar encima de lo nuevo.
        let _ = fs::remove_file(to);
        if let Some(kept) = aside {
            let _ = fs::rename(kept, to);
        }
        return Err(failed(error));
    }
    Ok(())
}

/// Abre una base de datos que ya existe, sin crearla ni cambiar su esquema.
fn open(path: &Path) -> Result<Connection, StorageError> {
    let conn =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(failed)?;
    profiles::register_name_collation(&conn).map_err(failed)?;
    Ok(conn)
}

fn failed(error: impl std::fmt::Display) -> StorageError {
    StorageError::Storage(error.to_string())
}

/// Las rutas de esta sesión y las que se eligen para la próxima.
pub struct DiskPlaces {
    locations: Locations,
    session: Session,
    store: Arc<SqliteStore>,
    /// Donde va lo descargado en esta sesión.
    downloads: PathBuf,
}

impl DiskPlaces {
    /// Lee de `store` la carpeta elegida para lo descargado. Si falta, por ejemplo por un disco
    /// desconectado, esta sesión usa la predeterminada.
    pub fn new(locations: Locations, session: Session, store: Arc<SqliteStore>) -> Self {
        let downloads = downloads(chosen(&store).as_deref(), &session);
        Self {
            locations,
            session,
            store,
            downloads,
        }
    }

    /// Carpeta de las imágenes en esta sesión. Es solo de la aplicación.
    pub fn images(&self) -> PathBuf {
        self.downloads.join(IMAGES)
    }

    /// Carpeta de los torrents en esta sesión. Es solo de la aplicación.
    pub fn torrents(&self) -> PathBuf {
        self.downloads.join(TORRENTS)
    }
}

/// Donde va lo descargado con esa elección: la predeterminada si la elegida no está.
fn downloads(chosen: Option<&Path>, session: &Session) -> PathBuf {
    chosen
        .map(|dir| dir.join(DOWNLOADS_DIR))
        .filter(|dir| dir.join(OURS).is_file())
        .unwrap_or_else(|| session.cache.clone())
}

fn chosen(store: &SqliteStore) -> Option<PathBuf> {
    store
        .text(DOWNLOADS_KEY)
        .ok()
        .flatten()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

impl StoragePlaces for DiskPlaces {
    fn places(&self) -> Places {
        let chosen = chosen(&self.store);
        let changed = downloads(chosen.as_deref(), &self.session) != self.downloads;
        let left = self.locations.data.clone().filter(|dir| {
            self.session.portable && *dir != self.session.data && dir.join(DB_FILE).exists()
        });
        Places {
            data: self.session.data.clone(),
            downloads: self.downloads.clone(),
            portable: self.session.portable,
            portable_next: self.locations.portable_next(),
            downloads_changed: changed,
            downloads_missing: chosen.is_some() && !changed && self.downloads == self.session.cache,
            downloads_chosen: chosen,
            left,
        }
    }

    fn set_portable(&self, on: bool) -> Result<(), StorageError> {
        let dir = self
            .locations
            .portable
            .as_ref()
            .ok_or(StorageError::NotWritable)?;
        let (off, mark) = (dir.join(OFF), dir.join(BRING));
        let unwritable = |_| StorageError::NotWritable;
        if on == self.locations.portable_next() {
            return Ok(());
        }
        if on == self.session.portable {
            // Se arrepintió antes de cerrar: no hay nada que traer.
            remove(&mark).map_err(unwritable)?;
        } else {
            fs::create_dir_all(dir).map_err(unwritable)?;
            fs::write(&mark, "").map_err(unwritable)?;
        }
        if on {
            remove(&off).map_err(unwritable)
        } else if fs::remove_dir(dir).is_ok() {
            // Solo se borra vacía: era la que se creó al activarlo.
            Ok(())
        } else {
            fs::write(&off, "").map_err(unwritable)
        }
    }

    fn set_downloads(&self, dir: Option<&Path>) -> Result<(), StorageError> {
        let Some(dir) = dir else {
            return self.store.save_setting(DOWNLOADS_KEY, "").map_err(failed);
        };
        let text = dir.to_str().ok_or(StorageError::NotWritable)?;
        let ours = dir.join(DOWNLOADS_DIR);
        if ours.exists() && !ours.join(OURS).is_file() {
            return Err(StorageError::Taken);
        }
        fs::create_dir_all(&ours)
            .and_then(|()| fs::write(ours.join(OURS), OURS_TEXT))
            .map_err(|_| StorageError::NotWritable)?;
        self.store.save_setting(DOWNLOADS_KEY, text).map_err(failed)
    }
}

fn remove(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::addon;
    use application::{AddonStore, ManageProfiles};

    /// Un equipo inventado: su carpeta de datos, la de caché y la del ejecutable.
    struct Machine(PathBuf);

    impl Machine {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("vttvbox-locations-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("app")).unwrap();
            Self(root)
        }

        fn locations(&self) -> Locations {
            Locations {
                data: Some(self.0.join("sistema")),
                cache: Some(self.0.join("sistema")),
                portable: Some(self.0.join("app").join(PORTABLE_DIR)),
            }
        }

        /// Abre la aplicación, como en cada arranque.
        fn start(&self) -> (DiskPlaces, Arc<SqliteStore>) {
            let locations = self.locations();
            let session = locations.prepare().unwrap();
            let store = Arc::new(SqliteStore::open(&session.database()).unwrap());
            (
                DiskPlaces::new(locations, session, store.clone()),
                store.clone(),
            )
        }

        fn portable(&self) -> PathBuf {
            self.0.join("app").join(PORTABLE_DIR)
        }
    }

    impl Drop for Machine {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(store: &SqliteStore) -> Vec<String> {
        let addons = store.list().unwrap();
        addons.into_iter().map(|addon| addon.name).collect()
    }

    #[test]
    fn each_system_gets_its_own_folders() {
        let env = |name: &str| match name {
            "HOME" => Some(PathBuf::from("/casa")),
            "LOCALAPPDATA" => Some(PathBuf::from("/local")),
            _ => None,
        };
        let dirs = |os| system_dirs(os, env);
        let path = |text: &str| Some(PathBuf::from(text));
        assert_eq!(
            dirs("windows"),
            (path("/local/vttvBox"), path("/local/vttvBox"))
        );
        assert_eq!(
            dirs("macos"),
            (
                path("/casa/Library/Application Support/vttvBox"),
                path("/casa/Library/Caches/vttvBox")
            )
        );
        assert_eq!(
            dirs("linux"),
            (
                path("/casa/.local/share/vttvBox"),
                path("/casa/.cache/vttvBox")
            )
        );
        let xdg = |name: &str| Some(PathBuf::from("/xdg").join(name));
        assert_eq!(
            system_dirs("linux", xdg),
            (
                path("/xdg/XDG_DATA_HOME/vttvBox"),
                path("/xdg/XDG_CACHE_HOME/vttvBox")
            )
        );
        assert_eq!(system_dirs("linux", |_| None), (None, None));
    }

    #[test]
    fn the_old_cache_moves_out_of_the_data_folder_and_the_database_stays() {
        let machine = Machine::new("split");
        let locations = Locations {
            cache: Some(machine.0.join("cache")),
            ..machine.locations()
        };
        let data = machine.0.join("sistema");
        fs::create_dir_all(data.join(IMAGES)).unwrap();
        fs::write(data.join(IMAGES).join("a.img"), "x").unwrap();
        fs::write(data.join(DB_FILE), "").unwrap();
        let session = locations.prepare().unwrap();
        assert!(machine.0.join("cache").join(IMAGES).join("a.img").exists());
        assert!(!data.join(IMAGES).exists());
        assert_eq!(session.database(), data.join(DB_FILE));
        assert!(session.database().exists());
    }

    #[test]
    fn a_folder_beside_the_app_makes_it_portable_and_starts_empty() {
        let machine = Machine::new("beside");
        machine.start().1.save(&addon("http://a", "A")).unwrap();
        fs::create_dir(machine.portable()).unwrap();
        let (places, store) = machine.start();
        assert!(names(&store).is_empty());
        let now = places.places();
        assert!(now.portable && now.portable_next);
        assert_eq!(now.data, machine.portable());
        assert_eq!(places.images(), machine.portable().join(IMAGES));
        assert_eq!(places.torrents(), machine.portable().join(TORRENTS));
        assert_eq!(now.left, Some(machine.0.join("sistema")));
    }

    #[test]
    fn switching_both_ways_brings_the_latest_data_and_deletes_nothing() {
        let machine = Machine::new("switch");
        let (places, store) = machine.start();
        assert!(!places.places().portable_next);
        ManageProfiles::new(store.clone()).create("Ana").unwrap();
        places.set_portable(true).unwrap();
        // Lo que se guarda entre pulsar y cerrar también viaja.
        store.save(&addon("http://a", "A")).unwrap();
        assert!(places.places().portable_next && !places.places().portable);
        drop((places, store));

        let (places, store) = machine.start();
        assert!(places.places().portable);
        assert_eq!(names(&store), ["A"]);
        assert_eq!(ManageProfiles::new(store.clone()).list().unwrap().len(), 1);
        store.save(&addon("http://b", "B")).unwrap();
        places.set_portable(false).unwrap();
        drop((places, store));

        let (places, store) = machine.start();
        assert!(!places.places().portable);
        assert_eq!(names(&store), ["A", "B"]);
        // Lo que había en el sistema sigue ahí con otro nombre, y no se vuelve a copiar.
        let kept = machine.0.join("sistema").join("vttvbox-anterior-1.db");
        assert_eq!(names(&SqliteStore::open(&kept).unwrap()), ["A"]);
        store.save(&addon("http://c", "C")).unwrap();
        drop((places, store));
        assert_eq!(names(&machine.start().1), ["A", "B", "C"]);
    }

    #[test]
    fn changing_your_mind_before_closing_leaves_everything_as_it_was() {
        let machine = Machine::new("undo");
        let (places, store) = machine.start();
        store.save(&addon("http://a", "A")).unwrap();
        places.set_portable(true).unwrap();
        places.set_portable(false).unwrap();
        assert!(!machine.portable().exists());
        places.set_portable(true).unwrap();
        drop((places, store));

        let (places, store) = machine.start();
        places.set_portable(false).unwrap();
        places.set_portable(true).unwrap();
        store.save(&addon("http://b", "B")).unwrap();
        drop((places, store));
        assert_eq!(names(&machine.start().1), ["A", "B"]);
    }

    #[test]
    fn data_that_cannot_be_brought_keeps_the_app_where_it_was() {
        let machine = Machine::new("broken");
        let (places, store) = machine.start();
        store.save(&addon("http://a", "A")).unwrap();
        places.set_portable(true).unwrap();
        drop((places, store));
        // Una carpeta con el nombre del archivo impide escribir la copia.
        let blocked = machine.portable().join(format!("{DB_FILE}.tmp"));
        fs::create_dir(&blocked).unwrap();
        let (places, store) = machine.start();
        assert!(!places.places().portable);
        assert_eq!(names(&store), ["A"]);
        drop((places, store));
        fs::remove_dir(&blocked).unwrap();
        assert!(machine.start().0.places().portable);
    }

    #[test]
    fn without_permission_beside_the_app_nothing_changes() {
        let machine = Machine::new("denied");
        let (places, _) = machine.start();
        // Un archivo donde iría la carpeta hace fallar la escritura en todos los sistemas.
        fs::write(machine.portable(), "").unwrap();
        assert_eq!(places.set_portable(true), Err(StorageError::NotWritable));
        assert!(!places.places().portable_next);
    }

    #[test]
    fn downloads_go_to_the_chosen_folder_and_come_back() {
        let machine = Machine::new("downloads");
        let disk = machine.0.join("disco");
        fs::create_dir_all(disk.join(IMAGES)).unwrap();
        fs::write(disk.join(IMAGES).join("vacaciones.jpg"), "mía").unwrap();
        let (places, store) = machine.start();
        places.set_downloads(Some(&disk)).unwrap();
        assert!(places.places().downloads_changed);
        // Hasta volver a abrir no se mueve nada.
        assert_eq!(places.images(), machine.0.join("sistema").join(IMAGES));
        drop((places, store));

        let (places, store) = machine.start();
        assert_eq!(places.images(), disk.join(DOWNLOADS_DIR).join(IMAGES));
        assert_eq!(places.torrents(), disk.join(DOWNLOADS_DIR).join(TORRENTS));
        assert!(!places.places().downloads_changed);
        // El motor borra su carpeta entera y las imágenes, lo que no reconocen.
        fs::create_dir_all(places.torrents()).unwrap();
        fs::remove_dir_all(places.torrents()).unwrap();
        let images = crate::DiskImages::new(places.images());
        use application::ImageCache;
        images.set_limit(0);
        assert!(!images.has("https://a.invalid/x"));
        assert_eq!(
            fs::read_to_string(disk.join(IMAGES).join("vacaciones.jpg")).unwrap(),
            "mía"
        );

        places.set_downloads(None).unwrap();
        drop((places, store));
        let (places, _) = machine.start();
        assert_eq!(places.images(), machine.0.join("sistema").join(IMAGES));
    }

    #[test]
    fn a_folder_of_someone_else_is_refused_and_a_missing_one_is_remembered() {
        let machine = Machine::new("taken");
        let (disk, taken) = (machine.0.join("disco"), machine.0.join("ajena"));
        fs::create_dir_all(taken.join(DOWNLOADS_DIR)).unwrap();
        fs::write(taken.join(DOWNLOADS_DIR).join("mío.txt"), "").unwrap();
        let (places, store) = machine.start();
        assert_eq!(places.set_downloads(Some(&taken)), Err(StorageError::Taken));
        assert_eq!(places.places().downloads_chosen, None);
        places.set_downloads(Some(&disk)).unwrap();
        drop((places, store));
        // El disco se desconecta.
        fs::remove_dir_all(&disk).unwrap();
        let (places, _) = machine.start();
        assert_eq!(places.images(), machine.0.join("sistema").join(IMAGES));
        assert!(places.places().downloads_missing);
        // Volver a elegirla la prepara de nuevo.
        let dir = places.places().downloads_chosen.unwrap();
        fs::create_dir_all(&dir).unwrap();
        places.set_downloads(Some(&dir)).unwrap();
        let next = places.places();
        assert!(next.downloads_changed && !next.downloads_missing);
        assert_eq!(places.places().downloads_chosen, Some(disk));
    }
}
