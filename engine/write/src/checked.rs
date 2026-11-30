//! [`write_bytes_checked`] and [`Verdict`]: bytes written, checked and kept
//! only when the check says so.

use crate::error::WriteError;
use std::io::{self, Write};
use xlsx_graft_spool::{SpillBuffer, SpillReader, SpoolError, SpoolFactory};

/// What a check of what was written says to do with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict<V> {
    /// Keep what was written.
    Keep(V),
    /// Do not keep what was written.
    Discard(V),
}

impl<V> Verdict<V> {
    /// The value, whichever the verdict.
    #[must_use]
    pub fn into_inner(self) -> V {
        match self {
            Self::Keep(value) | Self::Discard(value) => value,
        }
    }
}

/// How much of what is written is held in memory once it is spilled to a
/// spool.
const WRITE_BUFFER: usize = 64 * 1024;

/// Writes bytes by `write`, runs `check` on them, and appends them to `out`
/// only when the check returns [`Verdict::Keep`]. `out` is as it was for a
/// [`Verdict::Discard`], for an error of `check` and for a `write` that
/// returns `Ok(None)` or an error.
///
/// The bytes are held in memory until they pass `spill_bytes`, and then in a
/// spool `spools` makes, so the memory `write` and `check` take does not grow
/// with the size of the workbook. `check` reads them from the first byte, with a
/// reader that can seek. A `Keep` copies them to `out`, which holds the
/// whole of them then: a caller that cannot afford that writes to a file
/// ([`write_file_checked`](crate::write_file_checked)).
///
/// `write` gets the writer to pass to
/// [`PackageEdit::finish`](crate::PackageEdit::finish) and returns what it
/// returns, with the writer dropped from the value; `check` gets that
/// value. `Ok(None)` is returned when `write` returns `Ok(None)`, and
/// `check` is not called.
///
/// # Errors
///
/// The error `check` returns; a [`WriteError`] converted into `E` when
/// `write` returns one, when the spool cannot be made, written or read, or
/// when memory for `out` cannot be allocated.
pub fn write_bytes_checked<T, V, E: From<WriteError>>(
    spools: &mut dyn SpoolFactory,
    spill_bytes: u64,
    out: &mut Vec<u8>,
    write: impl FnOnce(&mut dyn Write) -> Result<Option<T>, WriteError>,
    check: impl FnOnce(T, &mut SpillReader<'_>) -> Result<Verdict<V>, E>,
) -> Result<Option<Verdict<V>>, E> {
    let mut writer = SpillWriter {
        buffer: SpillBuffer::new(),
        spools,
        spill_bytes,
    };
    let Some(written) = write(&mut writer)? else {
        return Ok(None);
    };
    let mut buffer = writer.buffer;
    let verdict = check(written, &mut buffer.reader())?;
    if let Verdict::Keep(_) = verdict {
        append_to(out, &mut buffer)?;
    }
    Ok(Some(verdict))
}

/// Appends all of `buffer` to `out`, which is as it was if that fails.
fn append_to(out: &mut Vec<u8>, buffer: &mut SpillBuffer) -> Result<(), WriteError> {
    let start = out.len();
    // A length no usize holds fails to be reserved, as one too large does.
    let len = usize::try_from(buffer.len()).unwrap_or(usize::MAX);
    let copied = (out.try_reserve_exact(len).map_err(io::Error::from))
        .and_then(|()| io::copy(&mut buffer.reader(), out));
    if let Err(error) = copied {
        out.truncate(start);
        return Err(WriteError::Io(error));
    }
    Ok(())
}

/// Converts a spool's failure into the `std::io::Error` `Write::write`
/// returns.
fn spool_failed(SpoolError::Io(error): SpoolError) -> io::Error {
    error
}

/// What `write` writes to: a buffer that is spilled to a spool before it would
/// pass `spill_bytes`.
struct SpillWriter<'a> {
    buffer: SpillBuffer,
    spools: &'a mut dyn SpoolFactory,
    spill_bytes: u64,
}

impl Write for SpillWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let after = self.buffer.len().saturating_add(bytes.len() as u64);
        if after > self.spill_bytes {
            self.buffer
                .spill(self.spools, WRITE_BUFFER)
                .map_err(spool_failed)?;
        }
        self.buffer.append(bytes).map_err(spool_failed)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
