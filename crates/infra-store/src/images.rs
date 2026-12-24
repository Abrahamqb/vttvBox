//! Imágenes de catálogo guardadas en disco, con tope de espacio y caducidad (AD-84).

use application::ImageCache;
use std::collections::HashMap;
use std::fs::{self, File, FileTimes};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// TMDB prohíbe guardar lo suyo más de 6 meses.
pub(crate) const MAX_AGE: Duration = Duration::from_secs(180 * 24 * 60 * 60);
const EXTENSION: &str = "img";

/// Un archivo por imagen, llamado `{clave}_{peso}.img`: la fecha de modificación es la de descarga
/// y la de acceso, la del último uso. La carpeta es solo suya: lo que no reconoce se borra.
pub struct DiskImages {
    dir: PathBuf,
    /// Lo fija `set_limit`; hasta entonces no se borra nada por espacio.
    limit: AtomicU64,
    /// shortcut: no ve lo que escribe otra ventana del programa abierta a la vez; la siguiente
    /// limpieza lo corrige. Mirar el disco si se permiten varias a propósito.
    ///
    /// `None` hasta la primera limpieza de la sesión.
    index: Mutex<Option<Index>>,
}

/// Lo que hay en la carpeta, para saber si una imagen está sin tocar el disco.
#[derive(Default)]
struct Index {
    /// Peso en bytes de cada clave.
    files: HashMap<String, u64>,
    used: u64,
}

impl Index {
    fn add(&mut self, key: String, len: u64) -> Option<u64> {
        self.used += len;
        let old = self.files.insert(key, len);
        self.used -= old.unwrap_or(0);
        old
    }

    fn remove(&mut self, key: &str) -> Option<u64> {
        let len = self.files.remove(key)?;
        self.used -= len;
        Some(len)
    }
}

impl DiskImages {
    /// Usa la carpeta `dir`, que debe ser solo para esto: lo que no reconoce se borra.
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            limit: AtomicU64::new(u64::MAX),
            index: Mutex::default(),
        }
    }

    fn limit(&self) -> u64 {
        self.limit.load(Ordering::Relaxed)
    }

    fn index(&self) -> MutexGuard<'_, Option<Index>> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn path(&self, key: &str, len: u64) -> PathBuf {
        self.dir.join(format!("{key}_{len}.{EXTENSION}"))
    }

    /// La clave y el peso de `url` si está guardada.
    fn find(&self, url: &str) -> Option<(String, u64)> {
        let mut index = self.index();
        let index = index.get_or_insert_with(|| self.trim(self.limit()));
        let key = key(url);
        if let Some(&len) = index.files.get(&key) {
            return Some((key, len));
        }
        // Guardada por una versión anterior, sin el título en el nombre: se renombra.
        let old = hashed(url);
        let len = index.remove(&old)?;
        fs::rename(self.path(&old, len), self.path(&key, len)).ok()?;
        index.add(key.clone(), len);
        Some((key, len))
    }

    /// Borra lo caducado, lo que no pesa lo que dice su nombre y, si aún se pasa de `goal`, lo que
    /// lleva más tiempo sin usarse. Devuelve lo que queda.
    fn trim(&self, goal: u64) -> Index {
        let now = SystemTime::now();
        let mut index = Index::default();
        let mut kept = Vec::new();
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let mut path = entry.path();
            // `DirEntry::metadata` puede traer fechas atrasadas en Windows.
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let len = meta.len();
            let expired = meta
                .modified()
                .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > MAX_AGE));
            let stem = (path.file_stem().and_then(|stem| stem.to_str()))
                .filter(|_| path.extension().is_some_and(|ext| ext == EXTENSION));
            let key = stem.and_then(|stem| match stem.rsplit_once('_') {
                Some((key, weight)) => (weight.parse() == Ok(len)).then(|| key.to_owned()),
                // Las versiones anteriores no ponían el peso.
                None => Some(stem.to_owned()),
            });
            let Some(key) = key.filter(|key| !expired && !index.files.contains_key(key)) else {
                let _ = fs::remove_file(&path);
                continue;
            };
            let named = self.path(&key, len);
            if path != named {
                if fs::rename(&path, &named).is_err() {
                    continue;
                }
                path = named;
            }
            index.add(key.clone(), len);
            kept.push((meta.accessed().ok(), key, path));
        }
        kept.sort();
        for (_, key, path) in kept {
            if index.used <= goal {
                break;
            }
            if fs::remove_file(path).is_ok() {
                index.remove(&key);
            }
        }
        index
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        // Se escribe aparte y se renombra: un cierre a medias no deja una portada cortada.
        let partial = self.dir.join(format!("{}.tmp", std::process::id()));
        fs::write(&partial, bytes)?;
        fs::rename(&partial, path)
    }
}

impl ImageCache for DiskImages {
    fn has(&self, url: &str) -> bool {
        self.find(url).is_some()
    }

    fn get(&self, url: &str) -> Option<Vec<u8>> {
        let (key, len) = self.find(url)?;
        let path = self.path(&key, len);
        // Un corte de luz puede dejar un archivo vacío o con ceros: se descarga otra vez.
        let Some(bytes) =
            (fs::read(&path).ok()).filter(|bytes| bytes.len() as u64 == len && is_image(bytes))
        else {
            if let Some(index) = self.index().as_mut() {
                index.remove(&key);
            }
            return None;
        };
        let _ = File::options()
            .write(true)
            .open(&path)
            .and_then(|file| file.set_times(FileTimes::new().set_accessed(SystemTime::now())));
        Some(bytes)
    }

    fn put(&self, url: &str, bytes: &[u8]) {
        let len = bytes.len() as u64;
        let mut index = self.index();
        let limit = self.limit();
        if !is_image(bytes) || len > limit {
            return;
        }
        let index = index.get_or_insert_with(|| self.trim(limit));
        if index.used + len > limit {
            // Un poco más de lo justo, para no recorrer la carpeta con cada imagen nueva.
            *index = self.trim((limit / 10 * 9).saturating_sub(len));
        }
        let key = key(url);
        // Sin poder guardar, la imagen se vuelve a descargar la próxima vez.
        if self.write(&self.path(&key, len), bytes).is_ok()
            && let Some(old) = index.add(key.clone(), len)
            && old != len
        {
            let _ = fs::remove_file(self.path(&key, old));
        }
    }

    fn set_limit(&self, bytes: u64) {
        let mut index = self.index();
        self.limit.store(bytes, Ordering::Relaxed);
        // Al abrir el programa espera a la primera imagen, que ya se pide fuera de la interfaz.
        if index.is_some() {
            *index = Some(self.trim(bytes));
        }
    }
}

/// Con qué nombre se guarda la imagen de `url`, sin el peso.
fn key(url: &str) -> String {
    title_key(url).unwrap_or_else(|| hashed(url))
}

/// `tt0133093_poster-small` para las de MetaHub, que llevan el ID de IMDb y el tamaño en la
/// dirección. Las demás (TMDB) no lo dicen. La dirección viene de fuera: al nombre del archivo
/// solo llegan letras minúsculas y cifras.
fn title_key(url: &str) -> Option<String> {
    let (host, path) = url
        .strip_prefix("https://")?
        .split_once(".metahub.space/")?;
    // Los dos servidores dan imágenes distintas del mismo título.
    let host = match host {
        "images" => "",
        "live" => "live-",
        _ => return None,
    };
    let mut parts = path.split('/');
    let (kind, size, id) = (parts.next()?, parts.next()?, parts.next()?);
    let word =
        |word: &str| (1..=20).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_lowercase());
    let digits = id.strip_prefix("tt")?;
    let is_id = (1..=12).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    (parts.eq(["img"]) && word(kind) && word(size) && is_id)
        .then(|| format!("{id}_{host}{kind}-{size}"))
}

fn hashed(url: &str) -> String {
    // Si otra versión de Rust cambia el hash, lo viejo se borra solo por desuso.
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Los formatos que dibuja la interfaz: JPEG, PNG y WebP.
fn is_image(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\xFF\xD8\xFF")
        || bytes.starts_with(b"\x89PNG\r\n\x1A\n")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: u64 = 1 << 20;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("vttvbox-images-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }

        fn open(&self, limit: u64) -> DiskImages {
            let images = DiskImages::new(self.0.clone());
            images.set_limit(limit);
            images
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = (fs::read_dir(&self.0).unwrap())
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                // Copias que un antivirus como Kaspersky deja un momento al borrar o renombrar.
                .filter(|name| !(name.ends_with(".tmp") && name.contains(".IMG")))
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn jpeg(len: usize) -> Vec<u8> {
        let mut bytes = b"\xFF\xD8\xFF".to_vec();
        bytes.resize(len, 7);
        bytes
    }

    fn file(images: &DiskImages, url: &str) -> PathBuf {
        let (key, len) = images.find(url).unwrap();
        images.path(&key, len)
    }

    fn set(images: &DiskImages, url: &str, times: FileTimes) {
        let file = File::options().write(true).open(file(images, url)).unwrap();
        file.set_times(times).unwrap();
    }

    fn ago(seconds: u64) -> SystemTime {
        SystemTime::now() - Duration::from_secs(seconds)
    }

    #[test]
    fn a_saved_image_survives_reopening_and_only_images_are_saved() {
        let folder = Folder::new("reopen");
        let images = folder.open(LIMIT);
        assert_eq!(images.get("a"), None);
        images.put("a", &jpeg(50));
        images.put("b", b"<html>error</html>");
        let reopened = folder.open(LIMIT);
        assert_eq!(reopened.get("a"), Some(jpeg(50)));
        assert_eq!(reopened.get("b"), None);
        fs::write(file(&images, "a"), [0; 50]).unwrap();
        assert_eq!(reopened.get("a"), None, "archivo dañado");
        reopened.put("a", &jpeg(50));
        assert!(reopened.get("a").is_some());
    }

    /// CA-49.8.
    #[test]
    fn the_file_is_named_after_the_title_the_size_and_the_weight() {
        const POSTER: &str = "https://images.metahub.space/poster/small/tt0133093/img";
        let folder = Folder::new("names");
        let names = || folder.names();
        // Lo que dejó la versión anterior sirve y se renombra, sin descargarlo otra vez.
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(folder.0.join(format!("{}.img", hashed(POSTER))), jpeg(50)).unwrap();
        let images = folder.open(LIMIT);
        assert!(images.has(POSTER) && !images.has("https://otra"));
        assert_eq!(images.get(POSTER), Some(jpeg(50)));
        assert_eq!(names(), ["tt0133093_poster-small_50.img"]);

        // Otro peso reemplaza al anterior; el otro servidor da otra imagen.
        images.put(POSTER, &jpeg(60));
        images.put(&POSTER.replace("images.", "live."), &jpeg(70));
        let both = [
            "tt0133093_live-poster-small_70.img",
            "tt0133093_poster-small_60.img",
        ];
        assert_eq!(names(), both);
        assert_eq!(images.index().as_ref().unwrap().used, 130);

        // Un archivo que no pesa lo que dice su nombre no se usa.
        fs::write(folder.0.join(both[1]), jpeg(20)).unwrap();
        assert_eq!(images.get(POSTER), None);
        assert!(!images.has(POSTER));
        assert!(!folder.open(LIMIT).has(POSTER));
        assert_eq!(names(), both[..1]);
    }

    #[test]
    fn only_a_plain_metahub_address_names_the_file() {
        for url in [
            "https://images.metahub.space/poster/small/tt1/../img",
            "https://images.metahub.space/poster/../tt1/img",
            "https://images.metahub.space/poster/small/tt1/img?x=1",
            "https://images.metahub.space/poster/small/tt/img",
            "https://images.metahub.space/poster/SMALL/tt1/img",
            "https://otro.metahub.space/poster/small/tt1/img",
            "https://image.tmdb.org/t/p/w342/tt1.jpg",
        ] {
            assert_eq!(title_key(url), None, "{url}");
        }
    }

    #[test]
    fn at_the_limit_the_least_recently_seen_goes_first() {
        let folder = Folder::new("limit");
        let images = folder.open(1000);
        for (url, seen) in [("a", 30), ("b", 20), ("c", 10)] {
            images.put(url, &jpeg(300));
            set(&images, url, FileTimes::new().set_accessed(ago(seen)));
        }
        // «a» era la más antigua, pero se acaba de ver.
        assert!(images.get("a").is_some());
        images.put("d", &jpeg(300));
        assert_eq!(images.get("b"), None);
        for url in ["a", "c", "d"] {
            assert!(images.get(url).is_some(), "{url}");
        }
        assert_eq!(images.trim(u64::MAX).used, 900);
        // Bajar el tope libera el espacio en el momento.
        set(&images, "c", FileTimes::new().set_accessed(ago(10)));
        images.set_limit(600);
        assert_eq!(images.trim(u64::MAX).used, 600);
        assert_eq!(images.get("c"), None);
    }

    #[test]
    fn old_downloads_and_leftovers_are_removed_on_the_next_session() {
        let folder = Folder::new("age");
        let images = folder.open(LIMIT);
        images.put("old", &jpeg(50));
        images.put("new", &jpeg(50));
        let expired = SystemTime::now() - MAX_AGE - Duration::from_secs(60);
        set(&images, "old", FileTimes::new().set_modified(expired));
        fs::write(folder.0.join("1.tmp"), b"a medias").unwrap();
        let reopened = folder.open(LIMIT);
        assert_eq!(reopened.get("old"), None);
        assert!(reopened.get("new").is_some());
        assert_eq!(folder.names().len(), 1);
    }

    #[test]
    fn an_unusable_folder_is_not_an_error() {
        let folder = Folder::new("blocked");
        fs::write(&folder.0, b"un archivo, no una carpeta").unwrap();
        let images = folder.open(LIMIT);
        images.put("a", &jpeg(50));
        assert_eq!(images.get("a"), None);
        fs::remove_file(&folder.0).unwrap();
    }
}
