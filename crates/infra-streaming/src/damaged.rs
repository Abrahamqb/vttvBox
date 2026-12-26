//! Piezas que llegan dañadas (HU-42, AD-75). `librqbit` las rechaza y las vuelve a pedir; el
//! almacenamiento anota el rechazo y aquí se evita que la lectura espere sin fin.

use crate::{ReadSeek, lock};
use std::collections::HashSet;
use std::io::{self, SeekFrom};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, ready};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncSeek, ReadBuf};
use tokio::time::Sleep;

/// Espera a que otro equipo mande bien una pieza rechazada, antes de saltarla.
pub(crate) const SKIP_AFTER: Duration = Duration::from_secs(5);
/// Principio y final del archivo que no se saltan: suelen llevar el índice, y sin él el video
/// no abre.
pub(crate) const KEEP_EDGES: u64 = 16 * 1024 * 1024;

/// Piezas de un torrent cuyo hash no coincidió.
pub(crate) struct Pieces {
    piece_len: u64,
    rejected: Mutex<HashSet<u64>>,
    /// Alguna pieza llegó dañada.
    pub(crate) damaged: Arc<AtomicBool>,
}

impl Pieces {
    /// Sin piezas rechazadas. `piece_len` es el tamaño de una pieza en bytes.
    pub(crate) fn new(piece_len: u64) -> Self {
        Self {
            piece_len: piece_len.max(1),
            rejected: Mutex::default(),
            damaged: Arc::default(),
        }
    }

    /// Anota que la pieza llegó dañada.
    pub(crate) fn rejected(&self, piece: u64) {
        lock(&self.rejected).insert(piece);
        self.damaged.store(true, Ordering::Relaxed);
    }

    /// La ventana de caché expulsó la pieza (AD-78): se empieza de cero con ella.
    pub(crate) fn forgotten(&self, piece: u64) {
        lock(&self.rejected).remove(&piece);
    }

    fn was_rejected(&self, at: u64) -> bool {
        lock(&self.rejected).contains(&(at / self.piece_len))
    }
}

/// Archivo del torrent que entrega ceros en lugar de una pieza dañada que no llega bien a
/// tiempo. Los datos rechazados no se entregan nunca.
pub(crate) struct SkipDamaged<S> {
    /// Flujo del que se lee.
    pub(crate) inner: S,
    /// Piezas rechazadas del torrent.
    pub(crate) pieces: Arc<Pieces>,
    /// Posición del archivo dentro del torrent.
    pub(crate) file_start: u64,
    /// Tamaño del archivo en bytes.
    pub(crate) size: u64,
    /// Cuánto se espera a una pieza rechazada antes de saltarla.
    pub(crate) wait: Duration,
    /// Bytes del principio y del final que no se saltan.
    pub(crate) keep_edges: u64,
    /// Posición de lectura dentro del archivo.
    pub(crate) position: u64,
    /// Hasta dónde se entregan ceros.
    pub(crate) skip_to: u64,
    /// Espera en curso por una pieza rechazada.
    pub(crate) timer: Option<Pin<Box<Sleep>>>,
}

impl<S> SkipDamaged<S> {
    /// Final de la pieza actual, si su hash ya falló y se puede saltar. La lectura lleva `wait`
    /// esperando una copia buena.
    fn damaged_until(&self) -> Option<u64> {
        let at = self.file_start + self.position;
        let end = (at / self.pieces.piece_len + 1) * self.pieces.piece_len - self.file_start;
        let inside = self.position >= self.keep_edges && end + self.keep_edges <= self.size;
        (inside && self.pieces.was_rejected(at)).then_some(end)
    }
}

impl<S: ReadSeek> AsyncRead for SkipDamaged<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = &mut *self;
        let mut expired = false;
        loop {
            if this.position < this.skip_to {
                let left = usize::try_from(this.skip_to - this.position).unwrap_or(usize::MAX);
                let len = left.min(buf.remaining());
                let next = this.position + len as u64;
                Pin::new(&mut this.inner).start_seek(SeekFrom::Start(next))?;
                ready!(Pin::new(&mut this.inner).poll_complete(cx))?;
                buf.initialize_unfilled_to(len).fill(0);
                buf.advance(len);
                this.position = next;
                return Poll::Ready(Ok(()));
            }
            let before = buf.filled().len();
            if let Poll::Ready(result) = Pin::new(&mut this.inner).poll_read(cx, buf) {
                this.timer = None;
                this.position += (buf.filled().len() - before) as u64;
                return Poll::Ready(result);
            }
            // Se salta después de volver a preguntar: la buena puede haber llegado ya.
            if std::mem::take(&mut expired)
                && let Some(end) = this.damaged_until()
            {
                tracing::warn!("se salta una pieza dañada que no llegó bien a tiempo");
                this.skip_to = end;
                continue;
            }
            let wait = this.wait;
            let timer = this
                .timer
                .get_or_insert_with(|| Box::pin(tokio::time::sleep(wait)));
            ready!(timer.as_mut().poll(cx));
            this.timer = None;
            expired = true;
        }
    }
}

impl<S: ReadSeek> AsyncSeek for SkipDamaged<S> {
    fn start_seek(mut self: Pin<&mut Self>, to: SeekFrom) -> io::Result<()> {
        self.skip_to = 0;
        self.timer = None;
        Pin::new(&mut self.inner).start_seek(to)
    }

    fn poll_complete(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<u64>> {
        let position = ready!(Pin::new(&mut self.inner).poll_complete(cx))?;
        self.position = position;
        Poll::Ready(Ok(position))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::time::Instant;

    fn skipping<S>(inner: S, pieces: &Arc<Pieces>, position: u64) -> SkipDamaged<S> {
        SkipDamaged {
            inner,
            pieces: pieces.clone(),
            file_start: 5,
            size: 35,
            wait: Duration::from_millis(20),
            keep_edges: 5,
            position,
            skip_to: 0,
            timer: None,
        }
    }

    #[test]
    fn only_a_rejected_piece_can_be_skipped_and_the_edges_never() {
        let pieces = Arc::new(Pieces::new(10));
        let until = |position| skipping((), &pieces, position).damaged_until();
        assert_eq!(until(5), None);
        for piece in 0..4 {
            pieces.rejected(piece);
        }
        assert!(pieces.damaged.load(Ordering::Relaxed));
        assert_eq!(until(0), None);
        assert_eq!(until(5), Some(15));
        assert_eq!(until(24), Some(25));
        assert_eq!(until(26), None);
        pieces.forgotten(1);
        assert_eq!(until(5), None);
    }

    /// Archivo que tiene los datos a partir de `ready`; con `wakes` a falso no avisa al tenerlos.
    struct Late {
        ready: Instant,
        sleep: Pin<Box<Sleep>>,
        wakes: bool,
        polls: u32,
    }

    impl Late {
        fn new(after: Duration, wakes: bool) -> Self {
            let ready = Instant::now() + after;
            Self {
                ready,
                sleep: Box::pin(tokio::time::sleep_until(ready)),
                wakes,
                polls: 0,
            }
        }
    }

    impl AsyncRead for Late {
        fn poll_read(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            self.polls += 1;
            let ready = if self.wakes {
                self.sleep.as_mut().poll(cx).is_ready()
            } else {
                self.polls > 1 && Instant::now() >= self.ready
            };
            if !ready {
                return Poll::Pending;
            }
            buf.put_slice(&[7; 4]);
            Poll::Ready(Ok(()))
        }
    }

    impl AsyncSeek for Late {
        fn start_seek(self: Pin<&mut Self>, _: SeekFrom) -> io::Result<()> {
            Ok(())
        }

        fn poll_complete(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<u64>> {
            Poll::Ready(Ok(0))
        }
    }

    /// Lee cuatro bytes de un archivo que los tiene pasados `after`, con 20 ms de espera.
    fn read(pieces: &Arc<Pieces>, after: Duration, wakes: bool) -> [u8; 4] {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(async {
                let mut got = [0; 4];
                skipping(Late::new(after, wakes), pieces, 5)
                    .read_exact(&mut got)
                    .await
                    .unwrap();
                got
            })
    }

    #[test]
    fn a_slow_check_that_ends_well_is_not_skipped() {
        let pieces = Arc::new(Pieces::new(10));
        assert_eq!(read(&pieces, Duration::from_millis(100), true), [7; 4]);
        assert!(!pieces.damaged.load(Ordering::Relaxed));
    }

    #[test]
    fn a_good_copy_that_arrives_during_the_wait_wins_over_the_zeros() {
        let pieces = Arc::new(Pieces::new(10));
        pieces.rejected(1);
        assert_eq!(read(&pieces, Duration::from_millis(10), false), [7; 4]);
    }
}
