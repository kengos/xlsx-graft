//! [`Feed`]: the ops of a write session, taken in chunks and read by the
//! session as one `BufRead`.
//!
//! A feed starts one thread of the library's, the session's thread, which
//! runs the session while the chunks arrive. Two channels pass messages
//! between the caller and the session's thread. The first sends each chunk (a
//! copy of it, because the caller's bytes are not kept past a call) or the end
//! of the ops from the caller to the session's thread, and has no buffer:
//! `send` waits until the session's thread receives the chunk. A chunk read to
//! its end is freed before the next is received, so the memory a feed needs is
//! the line the session is reading and one chunk. The second sends one signal
//! from the session's thread to the caller each time the session has read a
//! chunk to its end and asks for the next.
//!
//! [`Feed::send`] returns when it gets that signal. The session applies every
//! op it reads before it reads the next line, so when it asks for a chunk
//! after reading one, it has applied every line the chunk ends; a line the
//! chunk leaves unfinished is finished by the next chunk. A session that
//! stops (an op that is not valid, a line after `save`, a failure of the host)
//! returns from its thread and drops the sender of the second channel, so the
//! `recv` in `send` returns `Err` instead of the signal. [`Feed::finish`]
//! sends the end of the ops, which the session reads as the end of its input,
//! and waits for the thread. A feed dropped before that closes the first channel, so the
//! session's read fails and the session stops without saving, and waits for
//! the thread too.
//!
//! `chunks.rs` has the `BufRead` the session's thread reads.

mod chunks;

use crate::message;
use crate::status::XLSX_GRAFT_ERR_PANIC;
use chunks::{Chunks, Piece};
use std::io::{self, BufRead};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::{Builder, JoinHandle};
use xlsx_graft_host::WriteReport;

/// How a session ended.
pub(crate) struct Done {
    /// The result of the session.
    pub(crate) report: WriteReport,
    /// The workbook, for a session that returns it in memory and is `ok`.
    pub(crate) workbook: Option<Vec<u8>>,
}

/// What a [`Feed::send`] came to.
pub(crate) enum Sent {
    /// The session has applied every line the chunk ends and takes more.
    Taken,
    /// The session stopped. The lines of the chunk before the line that stopped
    /// it have been applied, and the rest of the chunk (all of it when the
    /// session had stopped before the call) is discarded.
    Ended(Box<Done>),
}

/// What the session's thread runs.
type Job = Box<dyn FnOnce() -> Done + Send>;

/// The session's thread and the channels to it.
pub(crate) struct Feed {
    /// To the session's thread; `None` once closed.
    pieces: Option<SyncSender<Piece>>,
    /// From the session's thread, one signal for each chunk it has read to
    /// its end.
    taken: Receiver<()>,
    /// The session's thread; `None` once joined.
    thread: Option<JoinHandle<Done>>,
}

impl Feed {
    /// A feed whose session is `run`, called once on the session's thread
    /// with the ops.
    ///
    /// # Errors
    ///
    /// [`XLSX_GRAFT_ERR_IO`](crate::XLSX_GRAFT_ERR_IO), with the reason as
    /// the calling thread's message, when the thread cannot be started.
    pub(crate) fn start(
        run: impl FnOnce(&mut dyn BufRead) -> Done + Send + 'static,
    ) -> Result<Self, i32> {
        Self::start_on(run, |job| {
            Builder::new().name("xlsx-graft-write".into()).spawn(job)
        })
    }

    /// As [`start`](Self::start), starting the thread with `spawn`.
    fn start_on(
        run: impl FnOnce(&mut dyn BufRead) -> Done + Send + 'static,
        spawn: impl FnOnce(Job) -> io::Result<JoinHandle<Done>>,
    ) -> Result<Self, i32> {
        let (pieces, from_caller) = sync_channel(0);
        let (to_caller, taken) = sync_channel(1);
        let job: Job = Box::new(move || run(&mut Chunks::new(from_caller, to_caller)));
        let thread = spawn(job).map_err(message::failed)?;
        Ok(Self {
            pieces: Some(pieces),
            taken,
            thread: Some(thread),
        })
    }

    /// Gives the session the next chunk of the ops, which may end inside a
    /// line, and returns when the session has applied every line the chunk
    /// ends, or has stopped. An empty chunk is not sent. It is not called
    /// again after it returned [`Sent::Ended`]: a later call returns
    /// [`XLSX_GRAFT_ERR_PANIC`], the thread having been joined.
    ///
    /// # Errors
    ///
    /// [`XLSX_GRAFT_ERR_PANIC`] when the session's thread panicked.
    pub(crate) fn send(&mut self, chunk: &[u8]) -> Result<Sent, i32> {
        if chunk.is_empty() {
            return Ok(Sent::Taken);
        }
        let delivered = self
            .pieces
            .as_ref()
            .is_some_and(|pieces| pieces.send(Piece::Chunk(chunk.to_vec())).is_ok());
        if delivered && self.taken.recv().is_ok() {
            return Ok(Sent::Taken);
        }
        self.join().map(|done| Sent::Ended(Box::new(done)))
    }

    /// Ends the ops and waits for the session, which saves and verifies the
    /// workbook, to end.
    ///
    /// # Errors
    ///
    /// [`XLSX_GRAFT_ERR_PANIC`] when the session's thread panicked.
    pub(crate) fn finish(mut self) -> Result<Done, i32> {
        // The session is waiting for a chunk, or has stopped and no longer
        // reads: a send that fails changes nothing.
        let _ = self.pieces.take().map(|pieces| pieces.send(Piece::End));
        self.join()
    }

    /// Waits for the session's thread and returns how it ended. A thread
    /// already joined is [`XLSX_GRAFT_ERR_PANIC`].
    fn join(&mut self) -> Result<Done, i32> {
        let thread = self.thread.take().ok_or(XLSX_GRAFT_ERR_PANIC)?;
        thread.join().map_err(|_| XLSX_GRAFT_ERR_PANIC)
    }
}

impl Drop for Feed {
    /// Ends the session without saving: closes the channel the session reads,
    /// so its read fails, and waits for its thread, whose result is dropped.
    fn drop(&mut self) {
        self.pieces.take();
        let _ = self.join();
    }
}

#[cfg(test)]
mod tests;
