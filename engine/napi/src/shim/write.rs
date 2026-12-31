//! The write session of the N-API surface: `Write.path(...)` or
//! `Write.bytes(...)`, `send` each chunk of the ops, then `finish`
//! (`call/write.rs`).

use crate::call;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;

/// A write session: `status` first, then `send` until it returns
/// `XLSX_GRAFT_ERR_WRITE_ENDED` (12) or the ops end, then `finish`.
///
/// When any call returns `XLSX_GRAFT_ERR_PANIC` (2), every later call but
/// `close` returns it too, as the C ABI's header says: close the handle.
/// `finish` closes the handle, so a `send` after it returns
/// `XLSX_GRAFT_ERR_NULL_ARG` (1); `close` without a `finish` ends the session
/// without saving.
#[napi]
pub struct Write {
    inner: call::Write,
}

#[napi]
impl Write {
    /// Starts a session over the workbook at `input` (`null` creates one)
    /// that writes the file `output`. `options` is `{"policy": ...}` as JSON.
    #[napi(factory, catch_unwind)]
    pub fn path(input: Option<String>, output: String, options: String) -> Self {
        Write {
            inner: call::Write::path(input.as_deref(), &output, &options),
        }
    }

    /// Starts a session over the workbook in `input` (`null` creates one),
    /// copied first, that returns the workbook in memory.
    #[napi(factory, catch_unwind)]
    pub fn bytes(input: Option<Buffer>, options: String) -> Self {
        Write {
            inner: call::Write::bytes(input.as_deref(), &options),
        }
    }

    /// The start's status.
    #[napi(getter)]
    pub fn status(&self) -> i32 {
        self.inner.status
    }

    /// Why the host failed, when `status` is `XLSX_GRAFT_ERR_IO`.
    #[napi(getter)]
    pub fn message(&self) -> Option<String> {
        self.inner.message.clone()
    }

    /// The whole of what `message` says, when `message` says less.
    #[napi(getter)]
    pub fn detail(&self) -> Option<String> {
        self.inner.detail.clone()
    }

    /// Gives the session the next chunk of its ops; the C ABI's status.
    #[napi(catch_unwind)]
    pub fn send(&mut self, chunk: Buffer) -> i32 {
        self.inner.send(&chunk)
    }

    /// Ends the ops, and returns the result and the workbook; closes the
    /// session.
    #[napi(catch_unwind)]
    pub fn finish(&mut self) -> JsFinished {
        self.inner.finish().into()
    }

    /// Closes the session; one not finished ends without saving.
    #[napi(catch_unwind)]
    pub fn close(&mut self) {
        self.inner.close();
    }
}

/// What finishing a session came to.
#[napi(object)]
pub struct JsFinished {
    /// The C ABI's status code.
    pub status: i32,
    /// Why the host failed, when `status` is `XLSX_GRAFT_ERR_IO`.
    pub message: Option<String>,
    /// The whole of what `message` says, when `message` says less.
    pub detail: Option<String>,
    /// The result's JSON, present only when `status` is `XLSX_GRAFT_OK`.
    pub result: Option<String>,
    /// The workbook of a session in memory that is ok.
    pub workbook: Option<Buffer>,
}

impl From<call::Finished> for JsFinished {
    fn from(finished: call::Finished) -> Self {
        JsFinished {
            status: finished.status,
            message: finished.message,
            detail: finished.detail,
            result: finished.result,
            workbook: finished.workbook.map(Buffer::from),
        }
    }
}
