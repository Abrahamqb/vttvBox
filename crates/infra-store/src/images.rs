//! Imágenes de catálogo guardadas en disco, con tope de espacio y caducidad (AD-84).

use application::ImageCache;
use std::fs::{self, File, FileTimes};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// TMDB prohíbe guardar lo suyo más de 6 meses.
pub(crate) const MAX_AGE: Duration = Duration::from_secs(180 * 24 * 60 * 60);
const EXTENSION: &str = "img";

/// Un archivo por imagen: su fecha de modificación es la de descarga y la de acceso, la del
/// último uso. La carpeta es solo suya: lo que no reconoce se borra.
pub struct DiskImages {
    dir: PathBuf,
    /// Lo fija `set_limit`; hasta entonces no se borra nada por espacio.
    limit: AtomicU64,
    /// shortcut: no cuenta lo que escribe otra ventana del programa abierta a la vez; la
    /// siguiente limpieza lo corrige. Contar en disco si se permiten varias a propósito.
    ///
    /// Bytes ocupados. `None` hasta la primera limpieza de la sesión.
    used: Mutex<Option<u64>>,
}

impl DiskImages {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            limit: AtomicU64::new(u64::MAX),
            used: Mutex::default(),
        }
    }

    fn limit(&self) -> u64 {
        self.limit.load(Ordering::Relaxed)
    }

    fn used(&self) -> MutexGuard<'_, Option<u64>> {
        self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn path(&self, url: &str) -> PathBuf {
        // Si otra versión de Rust cambia el hash, lo viejo se borra solo por desuso.
        let mut hasher = DefaultHasher::new();
        url.hash(&mut hasher);
        self.dir
            .join(format!("{:016x}.{EXTENSION}", hasher.finish()))
    }

    /// Borra lo caducado y, si aún se pasa de `goal`, lo que lleva más tiempo sin usarse.
    /// Devuelve los bytes que quedan.
    fn trim(&self, goal: u64) -> u64 {
        let now = SystemTime::now();
        let mut kept = Vec::new();
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let path = entry.path();
            // `DirEntry::metadata` puede traer fechas atrasadas en Windows.
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let expired = meta
                .modified()
                .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > MAX_AGE));
            if expired || path.extension().is_none_or(|ext| ext != EXTENSION) {
                let _ = fs::remove_file(&path);
            } else {
                kept.push((meta.accessed().ok(), meta.len(), path));
            }
        }
        let mut used = kept.iter().map(|(_, len, _)| len).sum();
        kept.sort();
        for (_, len, path) in kept {
            if used <= goal {
                break;
            }
            if fs::remove_file(path).is_ok() {
                used -= len;
            }
        }
        used
    }

    fn write(&self, url: &str, bytes: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        // Se escribe aparte y se renombra: un cierre a medias no deja una portada cortada.
        let partial = self.dir.join(format!("{}.tmp", std::process::id()));
        fs::write(&partial, bytes)?;
        fs::rename(&partial, self.path(url))
    }
}

impl ImageCache for DiskImages {
    fn get(&self, url: &str) -> Option<Vec<u8>> {
        self.used().get_or_insert_with(|| self.trim(self.limit()));
        let path = self.path(url);
        // Un corte de luz puede dejar un archivo vacío o con ceros: se descarga otra vez.
        let bytes = fs::read(&path).ok().filter(|bytes| is_image(bytes))?;
        let _ = File::options()
            .write(true)
            .open(&path)
            .and_then(|file| file.set_times(FileTimes::new().set_accessed(SystemTime::now())));
        Some(bytes)
    }

    fn put(&self, url: &str, bytes: &[u8]) {
        let len = bytes.len() as u64;
        let mut used = self.used();
        let limit = self.limit();
        if !is_image(bytes) || len > limit {
            return;
        }
        let used = used.get_or_insert_with(|| self.trim(limit));
        if *used + len > limit {
            // Un poco más de lo justo, para no recorrer la carpeta con cada imagen nueva.
            *used = self.trim((limit / 10 * 9).saturating_sub(len));
        }
        // Sin poder guardar, la imagen se vuelve a descargar la próxima vez.
        if self.write(url, bytes).is_ok() {
            *used += len;
        }
    }

    fn set_limit(&self, bytes: u64) {
        let mut used = self.used();
        self.limit.store(bytes, Ordering::Relaxed);
        // Al abrir el programa espera a la primera imagen, que ya se pide fuera de la interfaz.
        if used.is_some() {
            *used = Some(self.trim(bytes));
        }
    }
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

    fn set(images: &DiskImages, url: &str, times: FileTimes) {
        let file = File::options().write(true).open(images.path(url)).unwrap();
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
        fs::write(images.path("a"), [0; 50]).unwrap();
        assert_eq!(reopened.get("a"), None, "archivo dañado");
        reopened.put("a", &jpeg(50));
        assert!(reopened.get("a").is_some());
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
        assert_eq!(images.trim(u64::MAX), 900);
        // Bajar el tope libera el espacio en el momento.
        set(&images, "c", FileTimes::new().set_accessed(ago(10)));
        images.set_limit(600);
        assert_eq!(images.trim(u64::MAX), 600);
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
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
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
