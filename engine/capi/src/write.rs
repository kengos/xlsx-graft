//! [`XlsxGraftWrite`]: one write session behind the write handle, and the
//! deciding logic of its entry points in safe Rust; `abi/write.rs` only
//! marshals.
//!
//! A handle is in one of two states. While it takes ops it holds a [`Feed`],
//! which runs the session on a thread of the library's;
//! once its session has stopped it holds the session's result. A policy that
//! is not valid gives a handle already in the state that holds the result:
//! the session never started, and its result says why. `options.rs` reads the
//! handle's options.

pub(crate) mod feed;
mod options;

use crate::status::{
    XLSX_GRAFT_ERR_PANIC, XLSX_GRAFT_ERR_WRITE_ENDED, XLSX_GRAFT_ERR_WRITE_PENDING,
};
use feed::{Done, Feed, Sent};
use std::cell::Cell;
use std::path::PathBuf;
use xlsx_graft_host::{Input, WriteReport, WriteRequest, WriteSetup, write_bytes, write_path};
use xlsx_graft_spool::TempFiles;

/// One write session: the ops it is sent, then its result.
pub struct XlsxGraftWrite {
    state: State,
    /// Set by an entry point whose call panicked: the handle may be
    /// half-changed, so every later call but the close is refused.
    poisoned: Cell<bool>,
}

enum State {
    /// The session takes ops.
    Taking(Feed),
    /// The session has stopped.
    Ended(Ended),
}

/// How a session ended, as the handle lends it.
#[derive(Default)]
struct Ended {
    /// The result as JSON.
    json: String,
    /// The workbook, for a session that returns it in memory and is `ok`.
    workbook: Option<Vec<u8>>,
}

impl Ended {
    /// `report` as JSON. `WriteReport::to_json` cannot fail in practice; a
    /// failure of it is an engine bug, and is returned as
    /// [`XLSX_GRAFT_ERR_PANIC`], as a caught panic is.
    fn of(report: &WriteReport, workbook: Option<Vec<u8>>) -> Result<Self, i32> {
        let json = report.to_json().map_err(|_| XLSX_GRAFT_ERR_PANIC)?;
        Ok(Self { json, workbook })
    }
}

impl XlsxGraftWrite {
    /// A session that opens the workbook at `input` (creates one when
    /// `None`) and writes the workbook to the file `output`, under the
    /// policy `options` gives.
    ///
    /// # Errors
    ///
    /// [`XLSX_GRAFT_ERR_INVALID_ARG`](crate::XLSX_GRAFT_ERR_INVALID_ARG) when
    /// `options` is not an object of the key `policy`;
    /// [`XLSX_GRAFT_ERR_PANIC`] when the result cannot be written as JSON;
    /// [`XLSX_GRAFT_ERR_IO`](crate::XLSX_GRAFT_ERR_IO) when the session's
    /// thread cannot be started.
    pub(crate) fn path(input: Option<&str>, output: &str, options: &[u8]) -> Result<Self, i32> {
        let input = input.map(PathBuf::from);
        let output = PathBuf::from(output);
        Self::begin(options, move |request| Done {
            report: write_path(request, input.as_deref(), &output),
            workbook: None,
        })
    }

    /// A session that opens the workbook `data` holds (creates one when
    /// `None`) and returns the workbook in memory, under the policy
    /// `options` gives.
    ///
    /// # Errors
    ///
    /// As [`path`](Self::path).
    pub(crate) fn bytes(data: Option<Vec<u8>>, options: &[u8]) -> Result<Self, i32> {
        Self::begin(options, move |request| {
            let (report, workbook) = write_bytes(request, data.as_deref(), &mut TempFiles::new());
            Done { report, workbook }
        })
    }

    /// A handle that takes ops for the session `run`, which runs on its own
    /// thread, or one that has stopped when the policy in `options` is not
    /// valid.
    fn begin(
        options: &[u8],
        run: impl FnOnce(WriteRequest<'_>) -> Done + Send + 'static,
    ) -> Result<Self, i32> {
        let policy = options::policy(options)?;
        let policy = policy.as_ref().map_or(Input::Absent, Input::Value);
        let state = match WriteSetup::read(policy) {
            Err(report) => State::Ended(Ended::of(&report, None)?),
            Ok(mut setup) => State::Taking(Feed::start(move |ops| run(setup.request(ops)))?),
        };
        Ok(Self::with(state))
    }

    /// A handle in `state`.
    fn with(state: State) -> Self {
        Self {
            state,
            poisoned: Cell::new(false),
        }
    }

    /// A handle that takes ops for `feed`.
    #[cfg(test)]
    pub(crate) fn taking(feed: Feed) -> Self {
        Self::with(State::Taking(feed))
    }

    /// Gives the session the next chunk of the ops and returns when the
    /// session has applied every line the chunk ends, or has stopped; a chunk
    /// of no bytes does nothing while the session takes ops.
    ///
    /// # Errors
    ///
    /// [`XLSX_GRAFT_ERR_WRITE_ENDED`] when the session has stopped, in this
    /// call or before. In the call that stopped it, the lines of the chunk before
    /// that line have been applied and the rest of the chunk is discarded; in a
    /// later call the whole chunk is discarded. The handle holds the result. [`XLSX_GRAFT_ERR_PANIC`] when the session's thread
    /// panicked, or the result cannot be written as JSON.
    pub(crate) fn send(&mut self, chunk: &[u8]) -> Result<(), i32> {
        let State::Taking(feed) = &mut self.state else {
            return Err(XLSX_GRAFT_ERR_WRITE_ENDED);
        };
        match feed.send(chunk)? {
            Sent::Taken => Ok(()),
            Sent::Ended(done) => {
                let Done { report, workbook } = *done;
                self.state = State::Ended(Ended::of(&report, workbook)?);
                Err(XLSX_GRAFT_ERR_WRITE_ENDED)
            }
        }
    }

    /// Ends the ops and waits for the session to end; a handle that has
    /// stopped is left as it is.
    ///
    /// # Errors
    ///
    /// [`XLSX_GRAFT_ERR_PANIC`] when the session's thread panicked, or the
    /// result cannot be written as JSON.
    pub(crate) fn finish(&mut self) -> Result<(), i32> {
        let taken = std::mem::replace(&mut self.state, State::Ended(Ended::default()));
        self.state = match taken {
            State::Taking(feed) => {
                let Done { report, workbook } = feed.finish()?;
                State::Ended(Ended::of(&report, workbook)?)
            }
            ended @ State::Ended(_) => ended,
        };
        Ok(())
    }

    /// The result's JSON.
    ///
    /// # Errors
    ///
    /// [`XLSX_GRAFT_ERR_WRITE_PENDING`] while the session takes ops.
    pub(crate) fn result(&self) -> Result<&str, i32> {
        Ok(&self.ended()?.json)
    }

    /// The workbook, `None` for a session that is not `ok` or does not return
    /// it in memory.
    ///
    /// # Errors
    ///
    /// [`XLSX_GRAFT_ERR_WRITE_PENDING`] while the session takes ops.
    pub(crate) fn workbook(&self) -> Result<Option<&[u8]>, i32> {
        Ok(self.ended()?.workbook.as_deref())
    }

    fn ended(&self) -> Result<&Ended, i32> {
        match &self.state {
            State::Taking(_) => Err(XLSX_GRAFT_ERR_WRITE_PENDING),
            State::Ended(ended) => Ok(ended),
        }
    }

    /// Whether a call on this handle panicked.
    pub(crate) fn is_poisoned(&self) -> bool {
        self.poisoned.get()
    }

    /// Marks the handle as unusable but for its close.
    pub(crate) fn poison(&self) {
        self.poisoned.set(true);
    }
}

#[cfg(test)]
mod tests;
