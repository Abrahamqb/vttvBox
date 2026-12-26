//! Dónde guarda la aplicación cada cosa: la única fuente de sus rutas (AD-141 a AD-144).

use crate::{SqliteStore, profiles};
use application::{Places, Stalled, StorageError, StoragePlaces};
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
/// El próximo arranque trae los datos del otro sitio. Está en la carpeta portable y en la de datos
/// del equipo, con el mismo texto: si no coinciden, se pidió en otro equipo (AD-144).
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
/// Última carpeta de torrents usada, en la tabla de preferencias.
const TORRENTS_KEY: &str = "torrents_dir";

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
    /// No se pudieron traer los datos y se usan los de antes.
    copy_failed: bool,
}

/// Cambio de modo pedido y sin terminar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    No,
    Here,
    /// Se pidió en otro equipo, y espera a que se abra allí.
    Elsewhere,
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
            copy_failed: false,
        })
    }

    fn beside(&self) -> Option<Session> {
        let dir = self.portable.clone()?;
        Some(Session {
            data: dir.clone(),
            cache: dir,
            portable: true,
            copy_failed: false,
        })
    }

    fn pending(&self) -> Pending {
        let Some(mark) = self.portable.as_ref().map(|dir| dir.join(BRING)) else {
            return Pending::No;
        };
        if !mark.exists() {
            return Pending::No;
        }
        let read = |path: &Path| fs::read_to_string(path).ok();
        let here = self.data.as_ref().and_then(|dir| read(&dir.join(BRING)));
        if here.is_some() && here == read(&mark) {
            Pending::Here
        } else {
            Pending::Elsewhere
        }
    }

    /// Si el próximo arranque en este equipo será portable.
    fn portable_next(&self) -> bool {
        let asked = self
            .portable
            .as_ref()
            .is_some_and(|dir| dir.is_dir() && !dir.join(OFF).exists());
        // Lo pedido en otro equipo no se aplica aquí: sigue el modo de antes.
        asked != (self.pending() == Pending::Elsewhere)
    }

    /// Quita la marca del equipo, y su carpeta si solo tenía eso.
    fn forget_request(&self) {
        if let Some(dir) = &self.data {
            let _ = remove(&dir.join(BRING));
            let _ = fs::remove_dir(dir);
        }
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
        let mark = mark.filter(|_| self.pending() == Pending::Here);
        let session = match (mark, chosen, other) {
            (Some(mark), Some(to), Some(from)) => {
                match bring(&from.database(), &to.database(), &mark) {
                    Ok(()) => {
                        self.forget_request();
                        to
                    }
                    // Mejor los datos de siempre que ninguno; se reintenta al volver a abrir.
                    Err(error) => {
                        tracing::error!(%error, "no se pudieron traer los datos");
                        Session {
                            copy_failed: true,
                            ..from
                        }
                    }
                }
            }
            (_, chosen, _) => chosen?,
        };
        // El último Inicio del proveedor que se retiró (AD-168).
        for dir in [&session.data, &session.cache] {
            let _ = fs::remove_file(dir.join("home-cinemeta.json"));
        }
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
    for name in [IMAGES, TORRENTS, "home-tmdb.json"] {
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

    /// Borra el vídeo temporal que quedara en la carpeta de la vez anterior, si era otra. Hay que
    /// llamarla antes de crear el motor de torrents.
    pub fn drop_old_torrents(&self) {
        let now = self.torrents();
        let old = self.store.text(TORRENTS_KEY).ok().flatten();
        let old = old.map(PathBuf::from).filter(|old| *old != now);
        // Se borra entera: solo si consta que es de la aplicación.
        // shortcut: si su disco no está conectado, se queda; guardar varias si llega a pasar.
        if let Some(old) = old.filter(|old| self.is_ours(old))
            && let Err(error) = fs::remove_dir_all(&old)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            // Sin anotar la nueva, se reintenta al volver a abrir.
            tracing::warn!(%error, "no se pudo borrar el vídeo temporal anterior");
            return;
        }
        if let Some(now) = now.to_str()
            && let Err(error) = self.store.save_setting(TORRENTS_KEY, now)
        {
            tracing::warn!(%error, "no se pudo anotar la carpeta del vídeo temporal");
        }
    }

    /// Si `torrents` es una carpeta de vídeo temporal de la aplicación.
    fn is_ours(&self, torrents: &Path) -> bool {
        let Some(dir) = torrents.parent().filter(|_| torrents.ends_with(TORRENTS)) else {
            return false;
        };
        let known = [&self.locations.cache, &self.locations.portable];
        known.into_iter().flatten().any(|known| known == dir)
            || (dir.ends_with(DOWNLOADS_DIR) && dir.join(OURS).is_file())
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
        let portable_next = self.locations.portable_next();
        let stalled = if self.locations.pending() == Pending::Elsewhere {
            Some(Stalled::OtherComputer)
        } else if self.session.copy_failed && portable_next != self.session.portable {
            Some(Stalled::CopyFailed)
        } else {
            None
        };
        Places {
            data: self.session.data.clone(),
            downloads: self.downloads.clone(),
            portable: self.session.portable,
            portable_next,
            stalled,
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
            self.locations.forget_request();
        } else {
            fs::create_dir_all(dir).map_err(unwritable)?;
            let data = self.locations.data.as_ref();
            let data = data.ok_or_else(|| failed("sin carpeta del sistema"))?;
            // Distinta en cada petición: basta para no confundir dos equipos.
            let now = std::time::UNIX_EPOCH.elapsed().map_err(failed)?;
            let request = format!("{}-{}", now.as_nanos(), std::process::id());
            fs::create_dir_all(data)
                .and_then(|()| fs::write(data.join(BRING), &request))
                .map_err(failed)?;
            fs::write(&mark, &request).map_err(unwritable)?;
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
        assert_eq!(places.places().stalled, Some(Stalled::CopyFailed));
        assert_eq!(names(&store), ["A"]);
        // Volver atrás cancela el cambio y deja de avisar.
        places.set_portable(false).unwrap();
        assert_eq!(places.places().stalled, None);
        places.set_portable(true).unwrap();
        drop((places, store));
        fs::remove_dir(&blocked).unwrap();
        let now = machine.start().0.places();
        assert!(now.portable && now.stalled.is_none());
    }

    #[test]
    fn a_switch_asked_on_another_computer_waits_for_it() {
        let machine = Machine::new("elsewhere");
        let system = machine.0.join("sistema");
        // El otro equipo tiene las mismas rutas y otros datos.
        let swap = |from: &str, to: &str| {
            fs::rename(&system, machine.0.join(from)).unwrap();
            let _ = fs::rename(machine.0.join(to), &system);
        };
        let (places, store) = machine.start();
        store.save(&addon("http://a", "A")).unwrap();
        places.set_portable(true).unwrap();
        drop((places, store));
        swap("equipo-1", "equipo-2");

        let (places, store) = machine.start();
        let now = places.places();
        assert!(!now.portable && !now.portable_next);
        assert_eq!(now.stalled, Some(Stalled::OtherComputer));
        store.save(&addon("http://b", "B")).unwrap();
        drop((places, store));
        swap("equipo-2", "equipo-1");

        // En el primero se termina, y ya vale en los dos.
        let (places, store) = machine.start();
        assert!(places.places().portable && places.places().stalled.is_none());
        assert_eq!(names(&store), ["A"]);
        assert!(!system.join(BRING).exists());
        places.set_portable(false).unwrap();
        drop((places, store));
        swap("equipo-1", "equipo-2");

        // Quitarlo tampoco deja los datos en el equipo equivocado.
        let (places, store) = machine.start();
        assert!(places.places().portable && places.places().portable_next);
        assert_eq!(names(&store), ["A"]);
        assert_eq!(
            names(&SqliteStore::open(&system.join(DB_FILE)).unwrap()),
            ["B"]
        );
        // Pedirlo aquí sustituye a lo pedido en el otro.
        places.set_portable(false).unwrap();
        assert_eq!(places.places().stalled, None);
        drop((places, store));
        let (places, store) = machine.start();
        assert!(!places.places().portable);
        assert_eq!(names(&store), ["A"]);
    }

    #[test]
    fn undoing_in_portable_mode_leaves_nothing_on_the_computer() {
        let machine = Machine::new("clean");
        fs::create_dir(machine.portable()).unwrap();
        let (places, _store) = machine.start();
        places.set_portable(false).unwrap();
        assert!(machine.0.join("sistema").exists());
        places.set_portable(true).unwrap();
        assert!(!machine.0.join("sistema").exists());
    }

    #[test]
    fn video_left_in_the_previous_folder_is_deleted_and_nothing_else() {
        let machine = Machine::new("video");
        let open = || {
            let (places, store) = machine.start();
            places.drop_old_torrents();
            (places, store)
        };
        // La aplicación se cierra sin apagar el motor.
        let leave = |places: &DiskPlaces| {
            fs::create_dir_all(places.torrents()).unwrap();
            fs::write(places.torrents().join("video"), "x").unwrap();
            places.torrents()
        };
        let disk = machine.0.join("disco");
        fs::create_dir_all(disk.join(TORRENTS)).unwrap();

        let (places, store) = open();
        let first = leave(&places);
        places.set_downloads(Some(&disk)).unwrap();
        drop((places, store));
        let (places, store) = open();
        assert!(!first.exists());
        let second = leave(&places);
        places.set_downloads(None).unwrap();
        places.set_portable(true).unwrap();
        drop((places, store));
        let (places, store) = open();
        assert!(!second.exists() && disk.join(TORRENTS).exists());
        let third = leave(&places);
        places.set_portable(false).unwrap();
        drop((places, store));
        let (places, store) = open();
        assert!(!third.exists());
        // La de esta sesión la limpia el motor.
        let current = leave(&places);
        places.drop_old_torrents();
        assert!(current.exists());

        // Una ruta que no consta como suya no se toca.
        let foreign = [disk.join(TORRENTS), disk.clone()];
        for path in foreign {
            let text = path.to_str().unwrap();
            store.save_setting(TORRENTS_KEY, text).unwrap();
            places.drop_old_torrents();
            assert!(path.exists());
        }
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
