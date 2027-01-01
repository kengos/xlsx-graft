//! The writers and the rewriters of the two parts on an output that takes no
//! more bytes: an error wherever it stops.

use super::Note;
use super::anchor::Frames;
use super::comments::{CommentsRewriter, Texts};
use super::existing::{Comments, Drawing, FIRST_BASE};
use super::vml::{DrawingRewriter, Shapes};
use crate::sheet::NewWorksheet;
use crate::{PartRewriter, PartWriter, WriteError};
use std::io::{self, Write};
use xlsx_graft_cell::CellRef;
use xlsx_graft_xml::XmlLimits;

/// An output that takes `left` bytes more.
struct Full {
    left: usize,
}

impl Write for Full {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = buf.len().min(self.left);
        self.left -= len;
        Ok(len)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Asserts that `write` fails on every output that has no room for all it writes.
fn fails_until_it_has_room(write: impl Fn(&mut dyn Write) -> Result<(), WriteError>) {
    let mut whole = Vec::new();
    write(&mut whole).unwrap();
    for left in 0..whole.len() {
        let error = write(&mut Full { left });
        assert!(matches!(error, Err(WriteError::Io(_))), "{left}: {error:?}");
    }
    write(&mut Full { left: whole.len() }).unwrap();
}

fn texts() -> Texts {
    Texts::new(vec![Note {
        cell: CellRef::parse("B2").unwrap(),
        text: "a & b".to_owned(),
        author: "Kim".to_owned(),
    }])
}

fn shapes() -> Shapes {
    Shapes {
        cells: vec![CellRef::parse("B2").unwrap()],
        frames: Frames::new(&NewWorksheet::new(false).column_spans()),
        held: Drawing {
            base: FIRST_BASE,
            has_type: false,
        },
    }
}

#[test]
fn a_new_part_that_cannot_be_written_whole_is_an_error() {
    fails_until_it_has_room(|out| texts().write(out));
    fails_until_it_has_room(|out| shapes().write(out));
}

#[test]
fn a_part_that_cannot_be_written_again_whole_is_an_error() {
    let limits = XmlLimits::default();
    let held = r#"<comments xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><authors><author>Lee</author></authors><commentList><comment ref="A1" authorId="0"><text/></comment></commentList></comments>"#;
    fails_until_it_has_room(|out| {
        let mut rewriter = CommentsRewriter::new(texts(), Comments::default(), limits);
        rewriter.rewrite(&mut held.as_bytes(), out)
    });
    for held in ["<xml><a/></xml>", "<xml/>"] {
        fails_until_it_has_room(|out| {
            let mut rewriter = DrawingRewriter::new(shapes(), limits);
            rewriter.rewrite(&mut held.as_bytes(), out)
        });
    }
}
