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
        let mut chunk = vec![0; SPILL_BUFFER];
        let mut offset = 0_u64;
        loop {
            let read = self.buffer.read_at(offset, &mut chunk)?;
            if read == 0 {
                return Ok(());
            }
            out.write_all(chunk.get(..read).unwrap_or_default())?;
            offset = offset.saturating_add(read as u64);
        }
    }
}
