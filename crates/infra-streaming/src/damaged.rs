//! Piezas que llegan dañadas (HU-42, AD-75). `librqbit` las rechaza y las vuelve a pedir, pero no
//! avisa; aquí se deduce de cómo usa el almacenamiento y se evita que la lectura espere sin fin.

use crate::{ReadSeek, lock};
use std::collections::HashMap;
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

#[derive(Clone, Copy, PartialEq)]
enum Piece {
    Written,
    /// Completa y leída para comprobar su hash.
    Checked,
    Rejected,
}

/// Estado de las piezas de un torrent, visto desde el almacenamiento.
pub(crate) struct Pieces {
    piece_len: u64,
    state: Mutex<HashMap<u64, Piece>>,
    /// Alguna pieza llegó dañada.
    pub(crate) damaged: Arc<AtomicBool>,
}

impl Pieces {
    pub(crate) fn new(piece_len: u64) -> Self {
        Self {
            piece_len: piece_len.max(1),
            state: Mutex::default(),
            damaged: Arc::default(),
        }
    }

    /// Se escribe en la posición `at` del torrent. Una pieza ya comprobada solo se vuelve a
    /// escribir si su hash no coincidió.
    pub(crate) fn written(&self, at: u64) {
        let mut state = lock(&self.state);
        let piece = state.entry(at / self.piece_len).or_insert(Piece::Written);
        if *piece == Piece::Checked {
            *piece = Piece::Rejected;
            self.damaged.store(true, Ordering::Relaxed);
        }
    }

    /// La ventana de caché expulsó la pieza (AD-78): se empieza de cero con ella.
    pub(crate) fn forgotten(&self, piece: u64) {
        lock(&self.state).remove(&piece);
    }

    pub(crate) fn read(&self, at: u64) {
        if let Some(piece @ Piece::Written) = lock(&self.state).get_mut(&(at / self.piece_len)) {
            *piece = Piece::Checked;
        }
    }

    fn checked(&self, at: u64) -> bool {
        matches!(
            lock(&self.state).get(&(at / self.piece_len)),
            Some(Piece::Checked | Piece::Rejected)
        )
    }
}

/// Archivo del torrent que entrega ceros en lugar de una pieza dañada que no llega bien a
/// tiempo. Los datos rechazados no se entregan nunca.
pub(crate) struct SkipDamaged<S> {
    pub(crate) inner: S,
    pub(crate) pieces: Arc<Pieces>,
    /// Posición del archivo dentro del torrent.
    pub(crate) file_start: u64,
    pub(crate) size: u64,
    pub(crate) wait: Duration,
    pub(crate) keep_edges: u64,
    pub(crate) position: u64,
    /// Hasta dónde se entregan ceros.
    pub(crate) skip_to: u64,
    pub(crate) timer: Option<Pin<Box<Sleep>>>,
}

impl<S> SkipDamaged<S> {
    /// Final de la pieza actual, si está dañada y se puede saltar. La lectura lleva `wait`
    /// esperándola: si ya se comprobó y sigue sin estar, es que se rechazó.
    fn damaged_until(&self) -> Option<u64> {
        let at = self.file_start + self.position;
        let end = (at / self.pieces.piece_len + 1) * self.pieces.piece_len - self.file_start;
        let inside = self.position >= self.keep_edges && end + self.keep_edges <= self.size;
        (inside && self.pieces.checked(at)).then_some(end)
    }
}

impl<S: ReadSeek> AsyncRead for SkipDamaged<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = &mut *self;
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
            let wait = this.wait;
            let timer = this
                .timer
                .get_or_insert_with(|| Box::pin(tokio::time::sleep(wait)));
            ready!(timer.as_mut().poll(cx));
            this.timer = None;
            if let Some(end) = this.damaged_until() {
                tracing::warn!("se salta una pieza dañada que no llegó bien a tiempo");
                this.pieces.damaged.store(true, Ordering::Relaxed);
                this.skip_to = end;
            }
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

    #[test]
    fn a_piece_is_rejected_only_when_it_is_written_again_after_its_check() {
        let pieces = Pieces::new(10);
        pieces.read(5);
        pieces.written(0);
        pieces.written(5);
        assert!(!pieces.checked(0));
        pieces.read(0);
        pieces.read(5);
        pieces.written(10);
        assert!(pieces.checked(9) && !pieces.checked(10));
        assert!(!pieces.damaged.load(Ordering::Relaxed));
        pieces.written(0);
        assert!(pieces.damaged.load(Ordering::Relaxed));
    }

    #[test]
    fn the_edges_of_the_file_are_never_skipped() {
        let pieces = Arc::new(Pieces::new(10));
        for at in [5, 15, 25, 35] {
            pieces.written(at);
            pieces.read(at);
        }
        let until = |position| {
            SkipDamaged {
                inner: (),
                pieces: pieces.clone(),
                file_start: 5,
                size: 35,
                wait: SKIP_AFTER,
                keep_edges: 5,
                position,
                skip_to: 0,
                timer: None,
            }
            .damaged_until()
        };
        assert_eq!(until(0), None);
        assert_eq!(until(5), Some(15));
        assert_eq!(until(24), Some(25));
        assert_eq!(until(26), None);
    }
}
