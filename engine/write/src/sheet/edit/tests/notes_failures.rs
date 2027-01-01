//! `notes` on a package whose bytes cannot be read: the error of the host, and not
//! a part that takes no note.

use super::notes::{TEXTS_PART, both};
use super::{SHEET, part};
use crate::WriteLimits;
use crate::notes::NotesError;
use crate::sheet::SheetEdit;
use std::cell::Cell;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::rc::Rc;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{Limits, Package};

/// A reader that fails at the position `bad` and after it.
struct Poisoned {
    inner: Cursor<Vec<u8>>,
    bad: Rc<Cell<u64>>,
}

impl Read for Poisoned {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.inner.position() >= self.bad.get() {
            return Err(io::Error::other("the disk went away"));
        }
        self.inner.read(buf)
    }
}

impl Seek for Poisoned {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.inner.seek(to)
    }
}

#[test]
fn a_part_whose_bytes_the_host_cannot_read_is_an_error_of_the_host() {
    let bytes = both("<comments/>", "<xml/>");
    let content = bytes
        .windows(11)
        .position(|window| window == b"<comments/>");
    let content = u64::try_from(content.unwrap()).unwrap();
    // The name of the part in its local header, and its content.
    let name = content - u64::try_from(TEXTS_PART.len()).unwrap();
    for position in [name, content] {
        let bad = Rc::new(Cell::new(u64::MAX));
        let reader = Poisoned {
            inner: Cursor::new(bytes.clone()),
            bad: Rc::clone(&bad),
        };
        let mut diagnostics = Diagnostics::new();
        let package = Package::open(reader, &Limits::default(), &mut diagnostics);
        let mut package = package.unwrap().unwrap();
        let limits = WriteLimits::default();
        let edit = SheetEdit::open(&mut package, &part(SHEET), &limits, &mut diagnostics);
        let edit = edit.unwrap().unwrap();
        bad.set(position);
        let error = edit.notes(&mut package).unwrap_err();
        let NotesError::Write(error) = error else {
            panic!("{error:?}");
        };
        assert!(error.to_string().ends_with("the disk went away"), "{error}");
    }
}
