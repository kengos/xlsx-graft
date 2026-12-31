//! [`Write`]: a C ABI write handle, owned, and what finishing it lends
//! copied out.
//!
//! A write whose start failed holds no handle: every call on it then passes
//! the C ABI a null handle, which it refuses with `XLSX_GRAFT_ERR_NULL_ARG`,
//! as it does for a write closed. So a JavaScript object used after its
//! close is refused rather than undefined behaviour. `XLSX_GRAFT_ERR_PANIC`
//! is passed through like any status.

use super::{Reason, owned, read, reason};
use xlsx_graft_capi::{
    XLSX_GRAFT_OK, XlsxGraftWrite, xlsx_graft_write_bytes, xlsx_graft_write_close,
    xlsx_graft_write_finish, xlsx_graft_write_path, xlsx_graft_write_result, xlsx_graft_write_send,
    xlsx_graft_write_workbook,
};

/// A write session started through the C ABI, closed by
/// [`finish`](Self::finish) or [`close`](Self::close), or when it is
/// dropped.
///
/// Not [`Send`]: the handle is used on the thread JavaScript runs on, and
/// dropped there too, when the garbage collector finalizes its object.
#[derive(Debug)]
pub struct Write {
    /// The handle, null once closed or when the start failed.
    handle: *mut XlsxGraftWrite,
    /// The start's status.
    pub status: i32,
    /// Why the host failed, when `status` is `XLSX_GRAFT_ERR_IO`.
    pub message: Option<String>,
    /// The whole of what `message` says, when `message` says less.
    pub detail: Option<String>,
}

/// What finishing a session came to, copied out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// `XLSX_GRAFT_OK`, or the status of the first call that refused.
    pub status: i32,
    /// Why the host failed, when `status` is `XLSX_GRAFT_ERR_IO`.
    pub message: Option<String>,
    /// The whole of what `message` says, when `message` says less.
    pub detail: Option<String>,
    /// The result's JSON, present only when `status` is `XLSX_GRAFT_OK`.
    pub result: Option<String>,
    /// The workbook of a session in memory that is ok.
    pub workbook: Option<Vec<u8>>,
}

impl Write {
    /// Starts a session over the workbook at `input` (creates one when
    /// `None`) that writes the file `output`, under `options`.
    #[must_use]
    pub fn path(input: Option<&str>, output: &str, options: &str) -> Self {
        let (input, input_len) =
            input.map_or((std::ptr::null(), 0), |path| (path.as_ptr(), path.len()));
        let mut handle = std::ptr::null_mut();
        // SAFETY: the strings are alive for the call, `handle` a writable
        // slot.
        let status = unsafe {
            xlsx_graft_write_path(
                input,
                input_len,
                output.as_ptr(),
                output.len(),
                options.as_ptr(),
                options.len(),
                &raw mut handle,
            )
        };
        Self::started(status, handle)
    }

    /// Starts a session over the workbook `input` holds (creates one when
    /// `None`), copied by the C ABI, that returns the workbook in memory.
    #[must_use]
    pub fn bytes(input: Option<&[u8]>, options: &str) -> Self {
        let (data, len) = input.map_or((std::ptr::null(), 0), |data| (data.as_ptr(), data.len()));
        let mut handle = std::ptr::null_mut();
        // SAFETY: the bytes and `options` are alive for the call, `handle` a
        // writable slot.
        let status = unsafe {
            xlsx_graft_write_bytes(data, len, options.as_ptr(), options.len(), &raw mut handle)
        };
        Self::started(status, handle)
    }

    /// The write a start with `status` made: it owns `handle` only when the
    /// status is `XLSX_GRAFT_OK`.
    fn started(status: i32, handle: *mut XlsxGraftWrite) -> Self {
        let Reason { message, detail } = reason(status);
        Self {
            handle: owned(status, handle),
            status,
            message,
            detail,
        }
    }

    /// Gives the session the next chunk of its ops; the C ABI's status as
    /// it is (`XLSX_GRAFT_ERR_WRITE_ENDED` once the session has stopped).
    pub fn send(&mut self, chunk: &[u8]) -> i32 {
        // SAFETY: the handle is live or null, which the C ABI refuses, and
        // the chunk is alive for the call.
        unsafe { xlsx_graft_write_send(self.handle, chunk.as_ptr(), chunk.len()) }
    }

    /// Ends the ops, copies the result and the workbook out, and closes the
    /// handle, whatever the outcome.
    pub fn finish(&mut self) -> Finished {
        let finished = match self.collect() {
            Ok((result, workbook)) => Finished {
                status: XLSX_GRAFT_OK,
                message: None,
                detail: None,
                result: Some(result),
                workbook,
            },
            Err(status) => {
                let Reason { message, detail } = reason(status);
                Finished {
                    status,
                    message,
                    detail,
                    result: None,
                    workbook: None,
                }
            }
        };
        self.close();
        finished
    }

    /// Finishes the session and copies its result and workbook out, or
    /// returns the status of the first call that returns one other than
    /// `XLSX_GRAFT_OK`.
    ///
    /// When `xlsx_graft_write_finish` fails, `xlsx_graft_write_result` returns
    /// the same status.
    fn collect(&self) -> Result<(String, Option<Vec<u8>>), i32> {
        // SAFETY: the handle is live or null, which the C ABI refuses.
        let finished = unsafe { xlsx_graft_write_finish(self.handle) };
        ok(finished)?;
        let (mut ptr, mut len) = (std::ptr::null(), 0);
        // SAFETY: the handle is live; the out pointers are writable slots.
        let lent = unsafe { xlsx_graft_write_result(self.handle, &raw mut ptr, &raw mut len) };
        // SAFETY: on OK the library lent `len` UTF-8 bytes, alive until the
        // close, which comes after the copy.
        let result = unsafe { read(lent, ptr, len) }.value.ok_or(lent)?;
        let (mut ptr, mut len) = (std::ptr::null(), 0);
        // SAFETY: the handle is live; the out pointers are writable slots.
        let lent = unsafe { xlsx_graft_write_workbook(self.handle, &raw mut ptr, &raw mut len) };
        ok(lent)?;
        // SAFETY: on OK the library lent `len` bytes at `ptr`, alive until
        // the close, which comes after the copy; a null `ptr` is no workbook.
        let workbook =
            (!ptr.is_null()).then(|| unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec());
        Ok((result, workbook))
    }

    /// Closes the handle, which ends a session not finished without saving;
    /// every later call passes a null handle, which the C ABI refuses.
    pub fn close(&mut self) {
        let handle = std::mem::replace(&mut self.handle, std::ptr::null_mut());
        // SAFETY: the handle is live or null, and nulled above so it is
        // closed once. A close cannot fail but by a panic, after which the
        // handle is closed all the same.
        unsafe { xlsx_graft_write_close(handle) };
    }
}

impl Drop for Write {
    fn drop(&mut self) {
        self.close();
    }
}

/// `Ok` for `XLSX_GRAFT_OK`, else the status.
fn ok(status: i32) -> Result<(), i32> {
    if status == XLSX_GRAFT_OK {
        return Ok(());
    }
    Err(status)
}

#[cfg(test)]
mod tests;
