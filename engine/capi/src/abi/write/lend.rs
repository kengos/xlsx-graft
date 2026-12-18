//! The two write entry points that lend what a session wrote: its result and
//! its workbook. Each only marshals; what a call decides is in `write.rs`.

use super::on;
use crate::abi::refuse_null;
use crate::write::XlsxGraftWrite;
use std::ptr;

/// Writes the result as UTF-8 JSON: a pointer into `*out_ptr` and the length
/// into `*out_len`. The bytes are not NUL-terminated, belong to the handle,
/// and live until its close.
///
/// Returns [`XLSX_GRAFT_ERR_WRITE_PENDING`](crate::XLSX_GRAFT_ERR_WRITE_PENDING)
/// while the session still takes ops, writing nothing.
///
/// # Safety
///
/// `write` must be null or a write handle not yet closed, used by one call at
/// a time, and each out pointer null or at one writable, aligned slot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xlsx_graft_write_result(
    write: *const XlsxGraftWrite,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> i32 {
    let body = || {
        refuse_null(write.is_null() || out_ptr.is_null() || out_len.is_null())?;
        // SAFETY: `write` is non-null, and a live handle by contract.
        let json = unsafe { &*write }.result()?;
        // SAFETY: the out pointers are non-null, and writable by contract.
        unsafe {
            out_ptr.write(json.as_ptr());
            out_len.write(json.len());
        }
        Ok(())
    };
    // SAFETY: `write` is null or a live handle by contract; the body's
    // reference to it ends with the body.
    unsafe { on(write, body) }
}

/// Writes the workbook of a session that returns it in memory and is `ok`: a
/// pointer into `*out_ptr` and the length into `*out_len`, which live until
/// the handle's close. For any other session the pointer is null and the
/// length 0, and the call returns [`XLSX_GRAFT_OK`](crate::XLSX_GRAFT_OK).
///
/// Returns [`XLSX_GRAFT_ERR_WRITE_PENDING`](crate::XLSX_GRAFT_ERR_WRITE_PENDING)
/// while the session still takes ops, writing nothing.
///
/// # Safety
///
/// As [`xlsx_graft_write_result`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xlsx_graft_write_workbook(
    write: *const XlsxGraftWrite,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> i32 {
    let body = || {
        refuse_null(write.is_null() || out_ptr.is_null() || out_len.is_null())?;
        // SAFETY: `write` is non-null, and a live handle by contract.
        let workbook = unsafe { &*write }.workbook()?.unwrap_or(&[]);
        let ptr = if workbook.is_empty() {
            ptr::null()
        } else {
            workbook.as_ptr()
        };
        // SAFETY: the out pointers are non-null, and writable by contract.
        unsafe {
            out_ptr.write(ptr);
            out_len.write(workbook.len());
        }
        Ok(())
    };
    // SAFETY: `write` is null or a live handle by contract; the body's
    // reference to it ends with the body.
    unsafe { on(write, body) }
}
