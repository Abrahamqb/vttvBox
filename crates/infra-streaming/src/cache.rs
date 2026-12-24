//! Ventana de caché de un torrent (AD-78): un solo archivo dividido en huecos del tamaño de
//! una pieza. Con el archivo lleno, una pieza nueva ocupa el hueco de la usada hace más
//! tiempo que no esté en la ventana de ninguna lectura.

use crate::damaged::Pieces;
use crate::lock;
use librqbit::ManagedTorrent;
use librqbit::storage::TorrentStorage;
use librqbit::{ManagedTorrentShared, TorrentMetadata};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::task::{Context, Poll, ready};
use tokio::io::{AsyncRead, AsyncSeek, ReadBuf};

/// Menor ventana con la que se abre un torrent, en bytes y en piezas.
const MIN_BYTES: u64 = 256 << 20;
const MIN_PIECES: u64 = 32;
/// Lo que se deja siempre libre en el disco.
pub(crate) const FREE_RESERVE: u64 = 1 << 30;
/// Tope de lo que se conserva del principio (cabecera) y del final (índice) de cada archivo.
pub(crate) const PIN_MAX: u64 = 16 << 20;

/// Bytes para la ventana: el ajuste, recortado al espacio libre. Un video que cabe entero en
/// lo que queda no necesita el mínimo.
pub(crate) fn budget(limit: u64, free: u64, piece: u64, video: u64) -> Result<u64, String> {
    let minimum = minimum(limit, piece).min(video + 2 * piece);
    let budget = limit.min(free.saturating_sub(FREE_RESERVE));
    if budget < minimum {
        let needed = (minimum + FREE_RESERVE).div_ceil(1 << 20);
        return Err(format!(
            "no hay espacio libre suficiente para este torrent: hacen falta {needed} MiB"
        ));
    }
    Ok(budget)
}

/// Un límite menor que el mínimo en bytes (solo en pruebas) manda sobre él.
fn minimum(limit: u64, piece: u64) -> u64 {
    MIN_BYTES.min(limit).max(MIN_PIECES * piece)
}

/// Cuánto se conserva a cada lado de la posición de lectura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Window {
    pin: u64,
    back: u64,
    ahead: u64,
}

fn window(capacity: u64, piece: u64, readers: u64) -> Window {
    let pin = (capacity / 32).min(PIN_MAX);
    let back = capacity / 8;
    // Lo que se deja fuera de la ventana, para las piezas que aún están llegando.
    let slack = (capacity / 16).max(8 * piece);
    let ahead = capacity.saturating_sub(2 * pin + back + slack) / readers.max(1);
    Window {
        pin,
        back,
        ahead: ahead.max(2 * piece),
    }
}

struct Slot {
    index: u64,
    used: u64,
}

struct Reader {
    file: usize,
    /// Posición dentro del torrent.
    position: u64,
}

#[derive(Default)]
struct State {
    slots: HashMap<u32, Slot>,
    free: Vec<u64>,
    /// Huecos que ya existen en el archivo.
    grown: u64,
    capacity: u64,
    clock: u64,
    readers: HashMap<u64, Reader>,
    next_reader: u64,
}

/// Caché en disco de un torrent: un archivo de tamaño fijo cuyos huecos se reutilizan según avanza
/// la lectura (AD-78).
pub(crate) struct Ring {
    path: PathBuf,
    piece: u64,
    /// Dónde empieza cada archivo dentro del torrent y cuánto mide.
    files: Vec<(u64, u64)>,
    data: File,
    /// Lo compartido por todas las aperturas para detectar piezas dañadas (AD-75).
    pub(crate) damage: Arc<Pieces>,
    state: Mutex<State>,
    torrent: OnceLock<Weak<ManagedTorrent>>,
}

/// En Windows el archivo se borra solo al cerrarse, aunque la aplicación muera.
fn create(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.create_new(true).read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const GENERIC_READ_WRITE_DELETE: u32 = 0xC001_0000;
        const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
        options
            .access_mode(GENERIC_READ_WRITE_DELETE)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE);
    }
    options.open(path)
}

#[cfg(windows)]
fn read_at(file: &File, offset: u64, mut buf: &mut [u8]) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    let mut offset = offset;
    while !buf.is_empty() {
        match file.seek_read(buf, offset)? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            n => {
                buf = &mut buf[n..];
                offset += n as u64;
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
fn write_at(file: &File, offset: u64, mut buf: &[u8]) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    let mut offset = offset;
    while !buf.is_empty() {
        match file.seek_write(buf, offset)? {
            0 => return Err(io::ErrorKind::WriteZero.into()),
            n => {
                buf = &buf[n..];
                offset += n as u64;
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn read_at(file: &File, offset: u64, buf: &mut [u8]) -> io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, buf, offset)
}

#[cfg(unix)]
fn write_at(file: &File, offset: u64, buf: &[u8]) -> io::Result<()> {
    std::os::unix::fs::FileExt::write_all_at(file, buf, offset)
}

impl Ring {
    /// `files` son los tamaños de los archivos del torrent, en su orden.
    pub(crate) fn new(
        path: PathBuf,
        piece: u64,
        files: impl Iterator<Item = u64>,
        budget: u64,
    ) -> io::Result<Arc<Self>> {
        let files = files
            .scan(0, |offset, len| {
                let start = *offset;
                *offset += len;
                Some((start, len))
            })
            .collect();
        let data = create(&path)?;
        Ok(Arc::new(Self {
            path,
            piece,
            files,
            data,
            damage: Arc::new(Pieces::new(piece)),
            state: Mutex::new(State {
                capacity: (budget / piece).max(1),
                ..State::default()
            }),
            torrent: OnceLock::new(),
        }))
    }

    /// Piezas que hay en la caché.
    #[cfg(test)]
    pub(crate) fn pieces(&self) -> usize {
        lock(&self.state).slots.len()
    }

    /// Lecturas dadas de alta.
    #[cfg(test)]
    pub(crate) fn readers(&self) -> usize {
        lock(&self.state).readers.len()
    }

    /// El disco sobre el que escribe `VideoOnlyStorage`.
    pub(crate) fn storage(self: &Arc<Self>) -> Box<dyn TorrentStorage> {
        Box::new(Storage(self.clone()))
    }

    /// Da de alta una lectura del archivo `file` y ajusta lo que librqbit pide por delante.
    /// Hay que darla de alta antes de abrir el flujo, que es lo que empieza a pedir piezas.
    pub(crate) fn reading(self: &Arc<Self>, torrent: &Arc<ManagedTorrent>, file: usize) -> Reading {
        let _ = self.torrent.set(Arc::downgrade(torrent));
        let id = {
            let mut state = lock(&self.state);
            state.next_reader += 1;
            let id = state.next_reader;
            let position = self.files.get(file).map_or(0, |&(start, _)| start);
            state.readers.insert(id, Reader { file, position });
            id
        };
        self.apply_lookahead();
        Reading {
            ring: self.clone(),
            id,
        }
    }

    /// `position` es relativa al archivo de la lectura.
    fn moved(&self, reader: u64, position: u64) {
        let mut state = lock(&self.state);
        if let Some(reader) = state.readers.get_mut(&reader)
            && let Some(&(start, _)) = self.files.get(reader.file)
        {
            reader.position = start + position;
        }
    }

    fn close_reader(&self, reader: u64) {
        lock(&self.state).readers.remove(&reader);
        self.apply_lookahead();
    }

    fn apply_lookahead(&self) {
        let ahead = {
            let state = lock(&self.state);
            window(
                state.capacity * self.piece,
                self.piece,
                state.readers.len() as u64,
            )
            .ahead
        };
        if let Some(torrent) = self.torrent.get().and_then(Weak::upgrade)
            && torrent.set_stream_lookahead(ahead).is_err()
        {
            // Sin el texto del error: puede traer nombres o direcciones del torrent.
            tracing::warn!("no se pudo ajustar la ventana de un torrent");
        }
    }

    /// Rangos de bytes del torrent que no se expulsan.
    fn protected(&self, state: &State) -> Vec<Range<u64>> {
        let window = window(
            state.capacity * self.piece,
            self.piece,
            state.readers.len() as u64,
        );
        let mut ranges = Vec::new();
        for reader in state.readers.values() {
            let Some(&(start, len)) = self.files.get(reader.file) else {
                continue;
            };
            let end = start + len;
            ranges.push(start..(start + window.pin).min(end));
            ranges.push(end.saturating_sub(window.pin).max(start)..end);
            ranges.push(
                reader.position.saturating_sub(window.back).max(start)
                    ..(reader.position + window.ahead).min(end),
            );
        }
        ranges
    }

    /// Piezas que se pueden expulsar, la usada hace más tiempo primero.
    // shortcut: recorre todos los huecos en cada expulsión; son unos miles. Si un torrent
    // usara piezas diminutas, mantener el orden aparte.
    fn victims(&self, state: &State) -> Vec<u32> {
        let protected = self.protected(state);
        let mut victims: Vec<_> = state
            .slots
            .iter()
            .filter(|&(&piece, _)| {
                let start = u64::from(piece) * self.piece;
                let end = start + self.piece;
                !protected.iter().any(|r| start < r.end && r.start < end)
            })
            .map(|(&piece, slot)| (slot.used, piece))
            .collect();
        victims.sort_unstable();
        victims.into_iter().map(|(_, piece)| piece).collect()
    }

    fn release(&self, piece: u32) {
        // Lo que vuelva a llegar de una pieza expulsada no es un rechazo.
        self.damage.forgotten(piece.into());
        let mut state = lock(&self.state);
        if let Some(slot) = state.slots.remove(&piece) {
            state.free.push(slot.index);
        }
    }

    /// Hueco de la pieza; si no tiene, uno libre, uno nuevo o el de una pieza expulsada.
    fn slot_for_write(&self, piece: u32) -> u64 {
        let mut shrunk = false;
        let index = loop {
            let victims = {
                let mut state = lock(&self.state);
                state.clock += 1;
                let used = state.clock;
                if let Some(slot) = state.slots.get_mut(&piece) {
                    slot.used = used;
                    return slot.index;
                }
                if state.grown < state.capacity && state.free.is_empty() && self.disk_is_full() {
                    // Sin sitio en el disco: el anillo se queda como está, sin bajar del
                    // mínimo, y la ventana se acorta.
                    let floor = MIN_BYTES.min(state.capacity * self.piece) / self.piece;
                    state.capacity = state.grown.max(floor).max(1);
                    shrunk = true;
                }
                let index = state.free.pop().or_else(|| {
                    (state.grown < state.capacity).then(|| {
                        state.grown += 1;
                        state.grown - 1
                    })
                });
                if let Some(index) = index {
                    state.slots.insert(piece, Slot { index, used });
                    break index;
                }
                self.victims(&state)
            };
            let torrent = self.torrent.get().and_then(Weak::upgrade);
            let evicted = torrent.is_some_and(|torrent| {
                victims
                    .into_iter()
                    .any(|victim| torrent.forget_piece(victim, || self.release(victim)))
            });
            if !evicted {
                // Todo está en uso: el único caso en que el archivo pasa del límite.
                let mut state = lock(&self.state);
                if state.free.is_empty() {
                    state.capacity = state.grown + 1;
                    tracing::debug!(slots = state.capacity, "la caché de torrents crece");
                }
            }
        };
        if shrunk {
            self.apply_lookahead();
        }
        index
    }

    fn disk_is_full(&self) -> bool {
        self.path
            .parent()
            .and_then(|dir| fs4::available_space(dir).ok())
            .is_some_and(|free| free < FREE_RESERVE)
    }

    /// Trozos `(posición en el archivo del anillo, rango del búfer)` de un acceso a `len`
    /// bytes a partir de `offset` en el archivo `file`, uno por pieza.
    fn parts(
        &self,
        file: usize,
        offset: u64,
        len: usize,
    ) -> anyhow::Result<Vec<(u32, u64, Range<usize>)>> {
        let &(start, _) = self
            .files
            .get(file)
            .ok_or_else(|| anyhow::anyhow!("el torrent no tiene el archivo {file}"))?;
        let mut absolute = start + offset;
        let mut done = 0;
        let mut parts = Vec::with_capacity(1);
        while done < len {
            let piece = u32::try_from(absolute / self.piece)?;
            let within = absolute % self.piece;
            let take = usize::try_from((self.piece - within).min((len - done) as u64))?;
            parts.push((piece, within, done..done + take));
            done += take;
            absolute += take as u64;
        }
        Ok(parts)
    }
}

struct Storage(Arc<Ring>);

impl TorrentStorage for Storage {
    fn init(&mut self, _: &ManagedTorrentShared, _: &TorrentMetadata) -> anyhow::Result<()> {
        Ok(())
    }

    // Quien llama impide que la pieza se olvide mientras se lee (AD-78).
    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        let ring = &self.0;
        for (piece, within, range) in ring.parts(file_id, offset, buf.len())? {
            let index = {
                let mut state = lock(&ring.state);
                state.clock += 1;
                let used = state.clock;
                let slot = state
                    .slots
                    .get_mut(&piece)
                    .ok_or_else(|| anyhow::anyhow!("la pieza {piece} no está en la caché"))?;
                slot.used = used;
                slot.index
            };
            read_at(&ring.data, index * ring.piece + within, &mut buf[range])?;
        }
        Ok(())
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        let ring = &self.0;
        for (piece, within, range) in ring.parts(file_id, offset, buf.len())? {
            let index = ring.slot_for_write(piece);
            write_at(&ring.data, index * ring.piece + within, &buf[range])?;
        }
        Ok(())
    }

    fn remove_file(&self, _: usize, _: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn remove_directory_if_empty(&self, _: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn ensure_file_length(&self, _: usize, _: u64) -> anyhow::Result<()> {
        Ok(())
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(Storage(self.0.clone())))
    }
}

/// Una lectura dada de alta en la ventana: mientras vive, no se expulsa lo que la rodea.
pub(crate) struct Reading {
    ring: Arc<Ring>,
    id: u64,
}

impl Drop for Reading {
    fn drop(&mut self) {
        self.ring.close_reader(self.id);
    }
}

/// Flujo de un archivo cuya posición mueve la ventana.
pub(crate) struct Windowed<S> {
    inner: S,
    reading: Reading,
    position: u64,
}

impl<S> Windowed<S> {
    /// Envuelve `inner` y anota en `reading` por dónde va la lectura.
    pub(crate) fn new(inner: S, reading: Reading) -> Self {
        Self {
            inner,
            reading,
            position: 0,
        }
    }

    fn moved(&mut self, position: u64) {
        self.position = position;
        self.reading.ring.moved(self.reading.id, position);
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Windowed<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        ready!(Pin::new(&mut self.inner).poll_read(cx, buf))?;
        let position = self.position + (buf.filled().len() - before) as u64;
        self.moved(position);
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncSeek + Unpin> AsyncSeek for Windowed<S> {
    fn start_seek(mut self: Pin<&mut Self>, to: io::SeekFrom) -> io::Result<()> {
        Pin::new(&mut self.inner).start_seek(to)
    }

    fn poll_complete(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<u64>> {
        let position = ready!(Pin::new(&mut self.inner).poll_complete(cx))?;
        self.moved(position);
        Poll::Ready(Ok(position))
    }
}

impl Drop for Ring {
    fn drop(&mut self) {
        // En Windows ya se borra al cerrar; en otros sistemas, aquí.
        if cfg!(not(windows))
            && let Err(error) = std::fs::remove_file(&self.path)
        {
            tracing::warn!(%error, "no se pudo borrar la caché de un torrent");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_shrinks_with_the_free_space_and_says_when_it_does_not_fit() {
        const MIB: u64 = 1 << 20;
        const GIB: u64 = 1 << 30;
        let fit = |free, video| budget(4 * GIB, free, 4 * MIB, video);
        assert_eq!(fit(100 * GIB, 60 * GIB), Ok(4 * GIB));
        assert_eq!(fit(3 * GIB, 60 * GIB), Ok(2 * GIB));
        assert_eq!(fit(GIB + 256 * MIB, 60 * GIB), Ok(256 * MIB));
        let error = fit(GIB + 255 * MIB, 60 * GIB).unwrap_err();
        assert!(error.contains("hacen falta 1280 MiB"), "{error}");
        // Un video pequeño solo pide sitio para él.
        assert_eq!(fit(GIB + 20 * MIB, 10 * MIB), Ok(20 * MIB));
    }
}
