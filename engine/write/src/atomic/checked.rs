//! [`write_file_checked`]: a file written, checked and renamed only when the
//! check says so.

use super::{create_beside, write_synced};
use crate::checked::Verdict;
use crate::error::WriteError;
use std::fs::File;
use std::io::{Seek, Write};
use std::path::Path;

/// Writes the file `path` by what `write` writes to a temporary file in the
/// same folder, runs `check` on that file, and renames it to `path` only
/// when the check returns [`Verdict::Keep`]. For a [`Verdict::Discard`], an
/// error of `check`, and a `write` that returns `Ok(None)` or an error, the
/// temporary file is removed and `path` is as it was, as for
/// [`write_file_atomically`](crate::write_file_atomically). Like that
/// function, it makes the temporary file in the same folder, copies (on Unix)
/// the permissions of the file replaced to it, and flushes and syncs it
/// before the rename.
///
/// `check` gets the file flushed, synced and positioned at its first byte,
/// to read what was written (it may seek), and the value `write` returned.
/// `write` gets the writer to pass to
/// [`PackageEdit::finish`](crate::PackageEdit::finish), and returns what it
/// returns, with the writer dropped from the value. `Ok(None)` is returned
/// when `write` returns `Ok(None)`, and `check` is not called.
///
/// # Errors
///
/// The error `check` returns; a [`WriteError`] converted into `E` when the
/// temporary file cannot be made, written, synced, rewound or renamed, or
/// `write` returns one.
pub fn write_file_checked<T, V, E: From<WriteError>>(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> Result<Option<T>, WriteError>,
    check: impl FnOnce(T, &mut File) -> Result<Verdict<V>, E>,
) -> Result<Option<Verdict<V>>, E> {
    let file = create_beside(path).map_err(WriteError::Io)?;
    let Some((written, mut file)) = write_synced(file, write)? else {
        return Ok(None);
    };
    file.rewind().map_err(WriteError::Io)?;
    let verdict = check(written, file.as_file_mut())?;
    if let Verdict::Keep(_) = verdict {
        file.persist(path)
            .map_err(|failed| WriteError::Io(failed.error))?;
    }
    Ok(Some(verdict))
}

#[cfg(test)]
mod tests;
