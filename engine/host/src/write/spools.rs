//! [`Spools`]: the scratch storage a session hands to each part it holds
//! open at once, and [`Dest`]: where the workbook is written.

mod shared;

use super::session::Sink;
use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::rc::Rc;
use xlsx_graft_spool::{Spool, SpoolFactory, TempFiles};

pub(super) use shared::SharedSpools;

/// The scratch storage of a session: a temporary file for each spool when the
/// workbook is written to a file, and the host's own factory when it is
/// written to memory. A `Spools` is a handle: a clone makes spools from the
/// same factory, so the writer of each sheet added owns one while the
/// session keeps one for the parts it writes at the end.
#[derive(Clone)]
pub(super) enum Spools<'s> {
    /// Each spool is an unnamed temporary file.
    Files,
    /// Each spool is made by the factory of the host that called
    /// `write_bytes`.
    Memory(Rc<RefCell<&'s mut dyn SpoolFactory>>),
}

impl SpoolFactory for Spools<'_> {
    fn create(&mut self) -> io::Result<Box<dyn Spool>> {
        match self {
            Self::Files => TempFiles::new().create(),
            Self::Memory(factory) => factory.borrow_mut().create(),
        }
    }
}

/// Where the workbook of a session is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dest<'a> {
    /// A file, replaced only when the workbook is written whole.
    Path(&'a Path),
    /// Memory.
    Bytes,
}

/// The scratch storage and the destination of `sink`.
pub(super) fn split(sink: Sink<'_>) -> (Spools<'_>, Dest<'_>) {
    match sink {
        Sink::Path(path) => (Spools::Files, Dest::Path(path)),
        Sink::Bytes(factory) => (Spools::Memory(Rc::new(RefCell::new(factory))), Dest::Bytes),
    }
}

#[cfg(test)]
mod tests;
