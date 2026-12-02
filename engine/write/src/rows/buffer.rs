//! The buffer of [`RowsWriter`] that holds the XML of the row being written
//! until it is deflated.

use super::RowsWriter;
use crate::error::WriteError;
use std::io::Write;

/// The most bytes the buffer of a writer keeps once a row is deflated. A row
/// can take megabytes (16,384 cells of long strings), and a writer that keeps
/// the buffer of the largest row it was given holds that memory until it is
/// finished, so the buffer is shrunk to this after each write.
const KEPT_BYTES: usize = 64 * 1024;

impl RowsWriter<'_> {
    /// Deflates `buffer`, then empties it and shrinks it to at most 64 KiB.
    /// A failure makes the writer unusable.
    pub(super) fn write_buffer(&mut self) -> Result<(), WriteError> {
        let written = self.deflate.write_all(&self.buffer);
        self.buffer.clear();
        self.buffer.shrink_to(KEPT_BYTES);
        if let Err(error) = written {
            self.failed = true;
            return Err(error.into());
        }
        Ok(())
    }
}
