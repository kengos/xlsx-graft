//! [`Feed`]: the ops of a write session, taken in chunks and read by the
//! session as one `BufRead`.
//!
//! `Feed` is a placeholder. It keeps every chunk until [`Feed::finish`], then
//! runs the session on the calling thread over what was kept, so a session
//! that stops early is only known at `finish`, and the memory is the size of
//! the ops. A later change replaces it with a thread that runs the session
//! while the chunks arrive; the shape of [`Feed::start`], [`Feed::send`] and
//! [`Feed::finish`] and of the closure `start` takes stays.

use std::io::{BufRead, Cursor};
use xlsx_graft_host::WriteReport;

/// How a session ended.
pub(crate) struct Done {
    /// The result of the session.
    pub(crate) report: WriteReport,
    /// The workbook, for a session that returns it in memory and is `ok`.
    pub(crate) workbook: Option<Vec<u8>>,
}

/// The session a feed runs: it reads the ops and ends with how it ended.
type Run = Box<dyn FnOnce(&mut dyn BufRead) -> Done + Send>;

/// The ops taken so far and the session that reads them.
pub(crate) struct Feed {
    ops: Vec<u8>,
    run: Run,
}

impl Feed {
    /// A feed whose session is `run`, called once with the ops.
    pub(crate) fn start(run: impl FnOnce(&mut dyn BufRead) -> Done + Send + 'static) -> Self {
        Self {
            ops: Vec::new(),
            run: Box::new(run),
        }
    }

    /// Takes the next chunk of the ops, which may end inside a line.
    pub(crate) fn send(&mut self, chunk: &[u8]) {
        self.ops.extend_from_slice(chunk);
    }

    /// Ends the ops and runs the session over them.
    pub(crate) fn finish(self) -> Done {
        (self.run)(&mut Cursor::new(self.ops))
    }
}

#[cfg(test)]
mod tests;
