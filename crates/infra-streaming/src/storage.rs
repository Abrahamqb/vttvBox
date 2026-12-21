//! Almacenamiento de un torrent que solo escribe en disco los videos (HU-40, AD-69).
//!
//! Por defecto `librqbit` crea todos los archivos del torrent, también los que no se eligieron,
//! y una pieza puede contener bytes de varios. Los bytes de los archivos descartados se guardan
//! solo en memoria, porque hacen falta para comprobar el hash de las piezas que comparten con
//! un video.

use crate::damaged::Pieces;
use crate::lock;
use anyhow::{Context, bail};
use domain::is_video_file;
use librqbit::storage::filesystem::FilesystemStorageFactory;
use librqbit::storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage};
use librqbit::{ManagedTorrentShared, TorrentMetadata};
use std::collections::BTreeMap;
use std::io::IoSlice;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Tope de memoria para los bytes descartados: como mucho son las dos piezas de los extremos
/// del video, y una pieza rara vez pasa de 32 MiB.
const MAX_DISCARDED_BYTES: usize = 128 * 1024 * 1024;

pub(crate) fn is_video_path(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| is_video_file(&name.to_string_lossy()))
}

#[derive(Clone)]
pub(crate) struct VideoOnlyFactory(pub(crate) Arc<Pieces>);

impl StorageFactory for VideoOnlyFactory {
    type Storage = VideoOnlyStorage;

    fn create(
        &self,
        shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<VideoOnlyStorage> {
        let videos = metadata
            .file_infos
            .iter()
            .map(|file| is_video_path(&file.relative_filename))
            .collect();
        Ok(VideoOnlyStorage {
            disk: Box::new(FilesystemStorageFactory::default().create(shared, metadata)?),
            videos,
            starts: metadata
                .file_infos
                .iter()
                .map(|file| file.offset_in_torrent)
                .collect(),
            pieces: self.0.clone(),
            discarded: Mutex::default(),
        })
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

/// Bytes de los archivos descartados, por archivo y posición de cada bloque recibido.
#[derive(Default)]
struct Discarded {
    blocks: BTreeMap<(usize, u64), Box<[u8]>>,
    bytes: usize,
}

impl Discarded {
    fn write(&mut self, file: usize, offset: u64, data: &[u8]) -> anyhow::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let old = self.blocks.get(&(file, offset)).map_or(0, |b| b.len());
        let bytes = self.bytes - old + data.len();
        if bytes > MAX_DISCARDED_BYTES {
            bail!("demasiados datos de archivos que no son video");
        }
        self.blocks.insert((file, offset), data.into());
        self.bytes = bytes;
        Ok(())
    }

    /// Los bloques llegan siempre en las mismas posiciones, pero se leen en otros tamaños.
    fn read(&self, file: usize, mut offset: u64, mut buf: &mut [u8]) -> anyhow::Result<()> {
        while !buf.is_empty() {
            let (&(_, start), block) = self
                .blocks
                .range((file, 0)..=(file, offset))
                .next_back()
                .context("datos no recibidos")?;
            let rest = usize::try_from(offset - start)
                .ok()
                .and_then(|skip| block.get(skip..))
                .filter(|rest| !rest.is_empty())
                .context("datos no recibidos")?;
            let len = rest.len().min(buf.len());
            let (head, tail) = buf.split_at_mut(len);
            head.copy_from_slice(&rest[..len]);
            buf = tail;
            offset += len as u64;
        }
        Ok(())
    }
}

pub(crate) struct VideoOnlyStorage {
    disk: Box<dyn TorrentStorage>,
    /// Por archivo del torrent, si es un video.
    videos: Vec<bool>,
    /// Posición de cada archivo dentro del torrent.
    starts: Vec<u64>,
    pieces: Arc<Pieces>,
    discarded: Mutex<Discarded>,
}

impl VideoOnlyStorage {
    fn on_disk(&self, file: usize) -> bool {
        self.videos.get(file).copied().unwrap_or(false)
    }

    /// Posición en el torrent; `None` si no hay bytes, que `librqbit` pide a veces al final de
    /// un archivo.
    fn at(&self, file: usize, offset: u64, len: usize) -> Option<u64> {
        let start = self.starts.get(file).filter(|_| len > 0)?;
        Some(start + offset)
    }
}

impl TorrentStorage for VideoOnlyStorage {
    fn init(
        &mut self,
        shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        // `librqbit` no crea en disco los archivos de relleno: los descartados se le presentan
        // así, solo al crear los archivos. El resto del motor ve los metadatos originales.
        let mut file_infos = metadata.file_infos.clone();
        for (file, video) in file_infos.iter_mut().zip(&self.videos) {
            file.attrs.padding |= !video;
        }
        let metadata = TorrentMetadata {
            info: metadata.info.clone(),
            torrent_bytes: metadata.torrent_bytes.clone(),
            info_bytes: metadata.info_bytes.clone(),
            file_infos,
        };
        self.disk.init(shared, &metadata)
    }

    fn pread_exact(&self, file: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        if let Some(at) = self.at(file, offset, buf.len()) {
            self.pieces.read(at);
        }
        if self.on_disk(file) {
            return self.disk.pread_exact(file, offset, buf);
        }
        lock(&self.discarded).read(file, offset, buf)
    }

    fn pwrite_all(&self, file: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        if let Some(at) = self.at(file, offset, buf.len()) {
            self.pieces.written(at);
        }
        if self.on_disk(file) {
            return self.disk.pwrite_all(file, offset, buf);
        }
        lock(&self.discarded).write(file, offset, buf)
    }

    fn pwrite_all_vectored(
        &self,
        file: usize,
        offset: u64,
        bufs: [IoSlice<'_>; 2],
    ) -> anyhow::Result<usize> {
        if let Some(at) = self.at(file, offset, bufs[0].len() + bufs[1].len()) {
            self.pieces.written(at);
        }
        if self.on_disk(file) {
            return self.disk.pwrite_all_vectored(file, offset, bufs);
        }
        let data = [&*bufs[0], &*bufs[1]].concat();
        lock(&self.discarded).write(file, offset, &data)?;
        Ok(data.len())
    }

    fn remove_file(&self, file: usize, filename: &Path) -> anyhow::Result<()> {
        if self.on_disk(file) {
            return self.disk.remove_file(file, filename);
        }
        Ok(())
    }

    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        self.disk.remove_directory_if_empty(path)
    }

    fn ensure_file_length(&self, file: usize, length: u64) -> anyhow::Result<()> {
        if self.on_disk(file) {
            return self.disk.ensure_file_length(file, length);
        }
        Ok(())
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(Self {
            disk: self.disk.take()?,
            videos: self.videos.clone(),
            starts: self.starts.clone(),
            pieces: self.pieces.clone(),
            discarded: Mutex::new(std::mem::take(&mut *lock(&self.discarded))),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discarded_bytes_are_read_across_blocks_and_gaps_are_errors() {
        let mut discarded = Discarded::default();
        discarded.write(1, 0, b"abcd").unwrap();
        discarded.write(1, 4, b"efgh").unwrap();
        discarded.write(1, 20, b"z").unwrap();
        // Un bloque repetido sustituye al anterior y no suma memoria.
        discarded.write(1, 4, b"EFGH").unwrap();
        discarded.write(1, 4, b"").unwrap();
        assert_eq!(discarded.bytes, 9);
        let mut buf = [0; 5];
        discarded.read(1, 2, &mut buf).unwrap();
        assert_eq!(&buf, b"cdEFG");
        assert!(discarded.read(1, 6, &mut buf).is_err());
        assert!(discarded.read(0, 0, &mut buf).is_err());
        assert!(discarded.read(2, 0, &mut buf).is_err());
        discarded.read(2, 0, &mut []).unwrap();
    }
}
