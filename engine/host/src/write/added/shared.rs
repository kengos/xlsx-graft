//! What a sheet the session added is given when it is added: its worksheet,
//! which the workbook holds as the part to write.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use xlsx_graft_write::sheet::NewWorksheet;
use xlsx_graft_write::{PartWriter, WriteError};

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
