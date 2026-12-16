//! [`Chunks`]: the chunks of the ops as the session's thread reads them.

use std::io::{self, BufRead, Read};
use std::sync::mpsc::{Receiver, SyncSender};

/// What the caller sends to the session's thread.
pub(super) enum Piece {
    /// The next chunk of the ops.
    Chunk(Vec<u8>),
    /// The ops have ended.
    End,
}

/// The chunks of the ops, read as one input.
pub(super) struct Chunks {
    /// From the caller.
    pieces: Receiver<Piece>,
    /// To the caller: one signal when a chunk has been read to its end.
    taken: SyncSender<()>,
    /// The chunk being read.
    chunk: Vec<u8>,
    /// How many bytes of `chunk` were read.
    at: usize,
    /// Whether a signal is to be sent to the caller once `chunk` is read to
    /// its end: false before the first chunk.
    owed: bool,
    /// Whether the ops have ended.
    ended: bool,
}

impl Chunks {
    /// The chunks received from `pieces`, which signal on `taken`.
    pub(super) fn new(pieces: Receiver<Piece>, taken: SyncSender<()>) -> Self {
        Self {
            pieces,
            taken,
            chunk: Vec::new(),
            at: 0,
            owed: false,
            ended: false,
        }
    }
}

impl BufRead for Chunks {
    /// The unread bytes of the chunk being read. When it is read to its end,
    /// signals the caller (the session has applied every line the chunk ends,
    /// because it reads the next line only after it applies the last one) and
    /// waits for the next chunk; an empty slice is the end of the ops.
    ///
    /// # Errors
    ///
    /// An io error when the sender of the chunks (the `Feed`) was dropped
    /// before the ops ended.
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.at == self.chunk.len() && !self.ended {
            // Free the chunk read to its end, so no copy of it is kept while
            // the next one is awaited or between calls.
            self.chunk = Vec::new();
            self.at = 0;
            if self.owed {
                // The channel holds one signal and the caller takes it
                // before it sends the next chunk, so it cannot be full; when
                // the `Feed` was dropped, `try_send` fails and no signal is
                // needed.
                let _ = self.taken.try_send(());
            }
            match self.pieces.recv() {
                Ok(Piece::Chunk(chunk)) => {
                    self.chunk = chunk;
                    self.owed = true;
                }
                Ok(Piece::End) => self.ended = true,
                Err(_) => {
                    return Err(io::Error::other("the ops were closed before they ended"));
                }
            }
        }
        Ok(&self.chunk[self.at..])
    }

    fn consume(&mut self, amount: usize) {
        self.at = (self.at + amount).min(self.chunk.len());
    }
}

impl Read for Chunks {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let available = self.fill_buf()?;
        let count = available.len().min(buffer.len());
        buffer[..count].copy_from_slice(&available[..count]);
        self.consume(count);
        Ok(count)
    }
}

#[cfg(test)]
mod tests;
