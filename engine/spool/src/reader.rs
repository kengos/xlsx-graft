//! [`SpillReader`]: a `Read + Seek` view of a [`SpillBuffer`].

use crate::{SpillBuffer, SpoolError};
use std::io::{self, Read, Seek, SeekFrom};

/// A `Read + Seek` view of every byte appended to a [`SpillBuffer`], from a
/// position of its own, for a reader that needs both (the zip reader that
/// checks a workbook just written). It reads with
/// [`read_at`](SpillBuffer::read_at), so the bytes it returns do not depend
/// on whether the buffer has spilled.
///
/// A position may be past the last byte; a read there returns 0. A seek to
/// a position below the start or past what a `u64` counts is an
/// `std::io::ErrorKind::InvalidInput` error and leaves the position as it
/// was. A spool's failure is the `std::io::Error` of the read.
pub struct SpillReader<'a> {
    buffer: &'a mut SpillBuffer,
    position: u64,
}

impl SpillBuffer {
    /// A reader positioned at the first byte.
    #[must_use]
    pub fn reader(&mut self) -> SpillReader<'_> {
        SpillReader {
            buffer: self,
            position: 0,
        }
    }
}

impl Read for SpillReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self
            .buffer
            .read_at(self.position, buf)
            .map_err(|SpoolError::Io(error)| error)?;
        self.position = self.position.saturating_add(read as u64);
        Ok(read)
    }
}

impl Seek for SpillReader<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let (base, delta) = match pos {
            SeekFrom::Start(position) => (position, 0),
            SeekFrom::End(delta) => (self.buffer.len(), delta),
            SeekFrom::Current(delta) => (self.position, delta),
        };
        let position = base.checked_add_signed(delta).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "a seek to a position below the start or past what a u64 counts",
            )
        })?;
        self.position = position;
        Ok(position)
    }
}
