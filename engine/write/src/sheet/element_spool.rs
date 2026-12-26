//! [`ElementSpool`]: the elements of one list of a worksheet, held until the
//! worksheet is written.

use crate::error::WriteError;
use std::io::Write;
use xlsx_graft_spool::{SpillBuffer, SpoolFactory};

/// The write buffer of the elements once spilled, and how many of their bytes
/// are read back at once.
const SPILL_BUFFER: usize = 8 * 1024;

/// The XML of elements added one at a time, with how many there are: in memory
/// until it would pass `spill_at` bytes, then in a spool behind an 8 KiB
/// write buffer.
#[derive(Debug)]
pub(crate) struct ElementSpool {
    buffer: SpillBuffer,
    count: usize,
}

impl ElementSpool {
    /// No element.
    pub(crate) fn new() -> Self {
        Self {
            buffer: SpillBuffer::new(),
            count: 0,
        }
    }

    /// How many elements were added.
    pub(crate) fn count(&self) -> usize {
        self.count
    }

    /// How many bytes the elements added take.
    pub(crate) fn len(&self) -> u64 {
        self.buffer.len()
    }

    /// Adds the XML of one element.
    ///
    /// # Errors
    ///
    /// [`WriteError::Spool`] when the scratch storage cannot be made or
    /// written; the element is then not added.
    pub(crate) fn push(
        &mut self,
        element: &[u8],
        spools: &mut dyn SpoolFactory,
        spill_at: u64,
    ) -> Result<(), WriteError> {
        let held = self.buffer.len().saturating_add(element.len() as u64);
        if !self.buffer.is_spilled() && held > spill_at {
            self.buffer.spill(spools, SPILL_BUFFER)?;
        }
        self.buffer.append(element)?;
        self.count = self.count.saturating_add(1);
        Ok(())
    }

    /// Writes the elements, in the order added. Every call writes the same
    /// bytes.
    ///
    /// # Errors
    ///
    /// [`WriteError::Spool`] when the scratch storage cannot be read, and
    /// [`WriteError::Io`] when writing to `out` fails.
    pub(crate) fn write_to(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        let length = self.buffer.len();
        self.write_range(out, 0, length)
    }

    /// Writes the `length` bytes of the elements that start at the byte
    /// `from`, in reads of at most 8 KiB.
    ///
    /// # Errors
    ///
    /// As [`write_to`](Self::write_to).
    pub(crate) fn write_range(
        &mut self,
        out: &mut dyn Write,
        from: u64,
        length: u64,
    ) -> Result<(), WriteError> {
        let mut chunk = vec![0; SPILL_BUFFER];
        let end = from.saturating_add(length);
        let mut offset = from;
        // At `end`, and past the bytes stored, the read is of no byte.
        loop {
            let most = usize::try_from(end.saturating_sub(offset))
                .map_or(SPILL_BUFFER, |left| left.min(SPILL_BUFFER));
            let read = self
                .buffer
                .read_at(offset, chunk.get_mut(..most).unwrap_or_default())?;
            if read == 0 {
                return Ok(());
            }
            out.write_all(chunk.get(..read).unwrap_or_default())?;
            offset = offset.saturating_add(read as u64);
        }
    }
}
