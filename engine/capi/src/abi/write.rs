//! The write handle's entry points: start a session over a path or bytes,
//! send it ops, end them, lend the result and the workbook, close it. Each
//! only marshals; what a call decides is in `write.rs`.
//!
//! A write handle changes with every call, so after a call that panicked
//! every later call on it but the close is refused with
//! [`XLSX_GRAFT_ERR_PANIC`](crate::XLSX_GRAFT_ERR_PANIC), touching nothing: a
//! panic may have left it half-changed. `lend.rs` has the two calls that lend
//! what the session wrote.

mod lend;

use super::{bytes, missing, refuse_null, run, text};
use crate::status::XLSX_GRAFT_ERR_PANIC;
use crate::write::XlsxGraftWrite;
pub use lend::{xlsx_graft_write_result, xlsx_graft_write_workbook};

/// Writes the handle `write` into `*out`.
///
/// # Safety
///
/// `out` must be non-null and a writable, aligned slot.
unsafe fn hand_out(out: *mut *mut XlsxGraftWrite, write: XlsxGraftWrite) {
    // SAFETY: `out` is non-null, aligned and writable (this function's
    // `# Safety`).
    unsafe { out.write(Box::into_raw(Box::new(write))) };
}

/// Runs `body` on the handle `write`, as [`run`] does, but refuses the call
/// without running `body` when an earlier call on the handle panicked, and
/// marks the handle when this call panics.
///
/// # Safety
///
/// `write` must be null or a write handle not yet closed, and `body` must
/// not hold a reference into it past its own end.
unsafe fn on(write: *const XlsxGraftWrite, body: impl FnOnce() -> Result<(), i32>) -> i32 {
    // SAFETY: `write` is null or a live handle (this function's `# Safety`);
    // the reference ends with this statement.
    if unsafe { write.as_ref() }.is_some_and(XlsxGraftWrite::is_poisoned) {
        return XLSX_GRAFT_ERR_PANIC;
    }
    let status = run(body);
    // SAFETY: as above; `body` has returned, so nothing else borrows it.
    let handle = unsafe { write.as_ref() };
    if status == XLSX_GRAFT_ERR_PANIC
        && let Some(write) = handle
    {
        write.poison();
    }
    status
}

/// Starts a session over the workbook at the UTF-8 path `input` (`input_len`
/// bytes, not NUL-terminated; `input_len` 0 for none, which makes a new
/// workbook) that writes the workbook to the file at the UTF-8 path
/// `output`, under `options` (`options_len` bytes of UTF-8 JSON,
/// `{"policy": {...}}`, the key optional), and writes a write handle into
/// `*out_write`.
///
/// Returns [`XLSX_GRAFT_OK`](crate::XLSX_GRAFT_OK) whenever the session could
/// start: a fault of the policy is the handle's result, and the handle
/// has stopped.
/// [`XLSX_GRAFT_ERR_INVALID_ARG`](crate::XLSX_GRAFT_ERR_INVALID_ARG) when a
/// path is not UTF-8 or `options` is not such an object,
/// [`XLSX_GRAFT_ERR_NULL_ARG`](crate::XLSX_GRAFT_ERR_NULL_ARG) when a pointer
/// that must not be null is,
/// [`XLSX_GRAFT_ERR_IO`](crate::XLSX_GRAFT_ERR_IO) when the library's thread
/// cannot be started (`xlsx_graft_error_message` and
/// `xlsx_graft_error_detail` say why); none of them writes `*out_write`.
///
/// # Safety
///
/// `input`, `output` and `options` must each be null or point at that many
/// readable bytes (a null one is no bytes when its length is 0, and refused
/// otherwise), and `out_write` be null or point at one writable, aligned
/// slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xlsx_graft_write_path(
    input: *const u8,
    input_len: usize,
    output: *const u8,
    output_len: usize,
    options: *const u8,
    options_len: usize,
    out_write: *mut *mut XlsxGraftWrite,
) -> i32 {
    run(|| {
        refuse_null(
            missing(input, input_len)
                || missing(output, output_len)
                || missing(options, options_len)
                || out_write.is_null(),
        )?;
        // SAFETY: none is missing, and the caller's contract gives each its
        // bytes for the call.
        let (input, output, options) = unsafe {
            (
                (input_len != 0)
                    .then(|| text(input, input_len))
                    .transpose()?,
                text(output, output_len)?,
                bytes(options, options_len),
            )
        };
        let write = XlsxGraftWrite::path(input, output, options)?;
        // SAFETY: `out_write` is non-null, and a writable slot by contract.
        unsafe { hand_out(out_write, write) };
        Ok(())
    })
}

/// Starts a session over the workbook in the `len` bytes at `data` (`len` 0
/// for none, which makes a new workbook) that returns the workbook in memory,
/// as [`xlsx_graft_write_path`] does for files.
///
/// The bytes are copied: they may be freed once the call returns.
///
/// # Safety
///
/// `data` and `options` must each be null or point at that many readable
/// bytes (a null one is no bytes when its length is 0, and refused
/// otherwise), and `out_write` be null or point at one writable, aligned
/// slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xlsx_graft_write_bytes(
    data: *const u8,
    len: usize,
    options: *const u8,
    options_len: usize,
    out_write: *mut *mut XlsxGraftWrite,
) -> i32 {
    run(|| {
        refuse_null(missing(data, len) || missing(options, options_len) || out_write.is_null())?;
        // SAFETY: neither is missing, and the caller's contract gives each
        // its bytes for the call.
        let (data, options) = unsafe { (bytes(data, len), bytes(options, options_len)) };
        let data = (!data.is_empty()).then(|| data.to_vec());
        let write = XlsxGraftWrite::bytes(data, options)?;
        // SAFETY: `out_write` is non-null, and a writable slot by contract.
        unsafe { hand_out(out_write, write) };
        Ok(())
    })
}

/// Gives the session the next `len` bytes of its ops at `chunk`, which may
/// end inside a line; `len` 0 does nothing. The bytes are not kept past the
/// call.
///
/// Returns [`XLSX_GRAFT_OK`](crate::XLSX_GRAFT_OK), or
/// [`XLSX_GRAFT_ERR_WRITE_ENDED`](crate::XLSX_GRAFT_ERR_WRITE_ENDED) when
/// the session has stopped (the lines of the chunk before the line that stopped
/// the session have been applied, and the rest of the chunk, or all of it in a
/// later call, is discarded; why is in the result),
/// [`XLSX_GRAFT_ERR_PANIC`](crate::XLSX_GRAFT_ERR_PANIC) after a panic of the
/// session's thread (then every call but the close returns it).
///
/// # Safety
///
/// `write` must be null or a write handle not yet closed, used by one call at
/// a time, and `chunk` null or point at `len` readable bytes (a null one is no
/// bytes when `len` is 0, and refused otherwise).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xlsx_graft_write_send(
    write: *mut XlsxGraftWrite,
    chunk: *const u8,
    len: usize,
) -> i32 {
    let body = || {
        refuse_null(write.is_null() || missing(chunk, len))?;
        // SAFETY: `chunk` is not missing, and the caller's contract gives
        // it `len` bytes for the call.
        let chunk = unsafe { bytes(chunk, len) };
        // SAFETY: `write` is non-null, and a live handle by contract.
        unsafe { &mut *write }.send(chunk)
    };
    // SAFETY: `write` is null or a live handle by contract; the body's
    // reference to it ends with the body.
    unsafe { on(write, body) }
}

/// Ends the ops and waits for the session to end: it saves the workbook and
/// verifies it in this call. A handle that has stopped, or was finished, is
/// left as it is and the call returns
/// [`XLSX_GRAFT_OK`](crate::XLSX_GRAFT_OK);
/// [`XLSX_GRAFT_ERR_PANIC`](crate::XLSX_GRAFT_ERR_PANIC) after a panic of the
/// session's thread (then every call but the close returns it).
///
/// # Safety
///
/// `write` must be null or a write handle not yet closed, used by one call at
/// a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xlsx_graft_write_finish(write: *mut XlsxGraftWrite) -> i32 {
    let body = || {
        refuse_null(write.is_null())?;
        // SAFETY: `write` is non-null, and a live handle by contract.
        unsafe { &mut *write }.finish()
    };
    // SAFETY: `write` is null or a live handle by contract; the body's
    // reference to it ends with the body.
    unsafe { on(write, body) }
}

/// Closes the write handle; what it lent is gone. Closed before
/// [`xlsx_graft_write_finish`], it ends the session without saving: no
/// workbook is written. A null `write` does nothing; either way the call
/// returns [`XLSX_GRAFT_OK`](crate::XLSX_GRAFT_OK) (or
/// [`XLSX_GRAFT_ERR_PANIC`](crate::XLSX_GRAFT_ERR_PANIC)).
///
/// # Safety
///
/// `write` must be null or a write handle not yet closed, used by no other
/// call. It is closed after the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xlsx_graft_write_close(write: *mut XlsxGraftWrite) -> i32 {
    run(|| {
        if !write.is_null() {
            // SAFETY: a live handle is a `Box` the library leaked, and the
            // caller gives it back only once.
            drop(unsafe { Box::from_raw(write) });
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests;
