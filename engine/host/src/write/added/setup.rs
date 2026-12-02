//! What a sheet the session added is given when it is added: its worksheet,
//! which the workbook holds as the part to write, and the [`Maker`] of the
//! writer of its rows.

use super::super::spools::Spools;
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_write::sheet::NewWorksheet;
use xlsx_graft_write::{PartWriter, RowsWriter, WriteError};

/// The worksheet of a sheet added, which the workbook holds as the part to
/// write and the [`AddedSheet`] fills.
pub(in super::super) type Shared = Rc<RefCell<NewWorksheet>>;

/// The [`PartWriter`] of a sheet added: it writes the [`Shared`] worksheet as
/// it is when the part is written.
pub(in super::super) struct SharedSheet(pub(in super::super) Shared);

impl PartWriter for SharedSheet {
    fn write(&mut self, out: &mut dyn io::Write) -> Result<(), WriteError> {
        self.0.borrow_mut().write(out)
    }
}

/// What a sheet added needs to open the writer of its rows when the first
/// row or cell is given.
pub(in super::super) struct Maker<'s> {
    /// Where the writer deflates the rows to once they pass `spill_at`.
    spools: Spools<'s>,
    /// How many deflated bytes of rows stay in memory.
    pub(super) spill_at: u64,
    /// The date system the workbook counts dates in.
    system: DateSystem,
}

impl<'s> Maker<'s> {
    /// A maker whose writers deflate into `spools`. For a workbook written to
    /// a file the writer spills from the first byte, because a session keeps
    /// the writer of every sheet added open at once and the sheets together
    /// would otherwise hold `memory_spill_at` bytes each; for a workbook
    /// written to memory the writer keeps `memory_spill_at` bytes before it
    /// spills, as the host's own scratch storage decides.
    pub(in super::super) fn new(
        spools: Spools<'s>,
        memory_spill_at: u64,
        system: DateSystem,
    ) -> Self {
        let spill_at = match spools {
            Spools::Files => 0,
            Spools::Memory(_) => memory_spill_at,
        };
        Self {
            spools,
            spill_at,
            system,
        }
    }

    /// A writer of rows with no row.
    pub(super) fn writer(&self) -> RowsWriter<'s> {
        let spools = Box::new(self.spools.clone());
        RowsWriter::with_spools(spools, self.spill_at, self.system)
    }
}
