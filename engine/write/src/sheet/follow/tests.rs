//! The marks of a formula: read whole wherever the writes are split, and
//! refused when they are not what [`open_mark`] and [`close_mark`] write.

use super::{Follower, Mark, close_mark, open_mark};
use crate::WriteError;
use crate::tests::Sink;
use std::io::{self, Write};

/// The formula `text` between the marks of `change_count` and `line`.
fn mark(change_count: usize, line: u64, text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mark = Some(Mark { change_count, line });
    open_mark(&mut out, mark).unwrap();
    out.extend_from_slice(text.as_bytes());
    close_mark(&mut out, mark).unwrap();
    out
}

/// What `write` gives through a [`Follower`] of `out` with no changes.
fn followed(
    out: &mut dyn io::Write,
    write: impl FnOnce(&mut Follower<'_>) -> Result<(), WriteError>,
) -> Result<(), WriteError> {
    let mut follower = Follower::new(out, None);
    let written = write(&mut follower);
    follower.finish(written)
}

/// What a [`Follower`] writes of `pieces`, written one at a time.
fn followed_pieces(pieces: &[&[u8]]) -> Result<String, WriteError> {
    let mut out = Vec::new();
    followed(&mut out, |out| {
        for piece in pieces {
            out.write_all(piece)?;
        }
        out.flush()?;
        Ok(())
    })?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn a_mark_is_the_change_count_the_line_and_the_text_between_three_characters_xml_does_not_allow() {
    assert_eq!(mark(2, 30, "A!B1"), b"\x012,30\x02A!B1\x03");
    let mut out = Vec::new();
    open_mark(&mut out, None).unwrap();
    close_mark(&mut out, None).unwrap();
    assert!(out.is_empty());
}

#[test]
fn marks_split_between_two_writes_are_removed() {
    let mut xml = b"<a>".to_vec();
    xml.extend(mark(0, 1, "S!A1&lt;&gt;&#13;&amp;amp;"));
    xml.extend_from_slice(b"</a><b>");
    xml.extend(mark(0, 2, "S!A2"));
    xml.extend_from_slice(b"</b>");
    let expected = "<a>S!A1&lt;&gt;&#13;&amp;amp;</a><b>S!A2</b>";
    for at in 0..=xml.len() {
        let (left, right) = xml.split_at(at);
        let got = followed_pieces(&[left, right]);
        assert_eq!(got.unwrap(), expected, "split at {at}");
    }
}

#[test]
fn a_mark_that_cannot_be_read_is_an_error() {
    let broken: [&[u8]; 11] = [
        b"\x01",
        b"\x010,1\x02S!A1",
        b"a\x02",
        b"a\x03",
        b"\x010,1\x03",
        b"\x01x,1\x02S!A1\x03",
        b"\x010,x\x02S!A1\x03",
        b"\x0101\x02S!A1\x03",
        b"\x010,1\x02\x010,1\x02S!A1\x03",
        b"\x010,1\x02S\x02A1\x03",
        b"\x010,1\x02\xff\x03",
    ];
    for bytes in broken {
        let error = followed_pieces(&[bytes]).unwrap_err();
        let WriteError::Io(error) = error else {
            panic!("{bytes:?}: {error:?}");
        };
        assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{bytes:?}");
    }
}

#[test]
fn a_failure_of_the_output_or_of_the_caller_is_returned() {
    let mut full = Sink::failing_after(0);
    let error = followed(&mut full, |out| Ok(out.write_all(b"<a>")?)).unwrap_err();
    assert!(matches!(error, WriteError::Io(_)), "{error:?}");
    let error = followed(&mut full, |out| Ok(out.write_all(&mark(0, 1, "S!A1"))?));
    assert!(matches!(error, Err(WriteError::Io(_))), "{error:?}");
    let error = followed(&mut Vec::new(), |out| {
        out.write_all(b"\x01")?;
        Err(WriteError::Unusable)
    })
    .unwrap_err();
    assert!(matches!(error, WriteError::Unusable), "{error:?}");
}

/// An output that takes every byte and fails to flush.
struct Unflushable;

impl io::Write for Unflushable {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("the disk is full"))
    }
}

#[test]
fn a_flush_is_passed_to_the_output() {
    let error = followed(&mut Unflushable, |out| Ok(out.flush()?)).unwrap_err();
    assert!(matches!(error, WriteError::Io(_)), "{error:?}");
}
