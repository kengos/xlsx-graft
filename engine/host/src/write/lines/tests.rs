//! `Lines`: how the ops are split into lines, which lines are skipped, and the
//! bound on a line's length.

use super::{Line, LineFault, Lines};
use std::io::{self, BufRead, Cursor, Read};

fn line(number: u64, text: &str) -> Option<Line> {
    Some(Line {
        number,
        bytes: text.as_bytes().to_vec(),
    })
}

#[test]
fn lines_are_split_at_line_breaks_with_the_break_removed() {
    let mut reader = Cursor::new(&b"a\nb\r\nc"[..]);
    let mut lines = Lines::new(&mut reader, 10);
    assert_eq!(lines.last(), 0);
    assert_eq!(lines.next().unwrap(), line(1, "a"));
    assert_eq!(lines.next().unwrap(), line(2, "b"));
    assert_eq!(lines.next().unwrap(), line(3, "c"));
    assert_eq!(lines.last(), 3);
    assert_eq!(lines.next().unwrap(), None);
    assert_eq!(lines.last(), 3);
}

#[test]
fn a_carriage_return_that_is_not_before_a_line_break_stays() {
    let mut reader = Cursor::new(&b"a\rb\r"[..]);
    let mut lines = Lines::new(&mut reader, 10);
    assert_eq!(lines.next().unwrap(), line(1, "a\rb\r"));
}

#[test]
fn lines_of_white_space_are_skipped_and_still_counted() {
    let mut reader = Cursor::new(&b"\n  \t\r\n\nx\n \n"[..]);
    let mut lines = Lines::new(&mut reader, 10);
    assert_eq!(lines.next().unwrap(), line(4, "x"));
    assert_eq!(lines.last(), 4);
    assert_eq!(lines.next().unwrap(), None);
    assert_eq!(lines.last(), 5);
}

#[test]
fn a_line_of_exactly_the_most_bytes_is_taken_with_either_line_break() {
    let mut reader = Cursor::new(&b"12345\n12345\r\n12345"[..]);
    let mut lines = Lines::new(&mut reader, 5);
    assert_eq!(lines.next().unwrap(), line(1, "12345"));
    assert_eq!(lines.next().unwrap(), line(2, "12345"));
    assert_eq!(lines.next().unwrap(), line(3, "12345"));
}

#[test]
fn a_longer_line_is_a_fault_whatever_ends_it() {
    for text in ["123456\n", "123456\r\n", "123456", "1234567890"] {
        let mut reader = Cursor::new(text.as_bytes());
        let fault = Lines::new(&mut reader, 5).next().unwrap_err();
        assert!(
            matches!(fault, LineFault::TooLong { number: 1, max: 5 }),
            "{text:?}: {fault:?}"
        );
    }
}

#[test]
fn a_line_too_long_is_read_only_up_to_the_most_bytes_plus_a_line_break() {
    let mut text = vec![b'a'; 1_000];
    text.extend_from_slice(b"\nnext\n");
    let mut reader = Cursor::new(text);
    let fault = Lines::new(&mut reader, 5).next().unwrap_err();
    assert!(matches!(fault, LineFault::TooLong { number: 1, max: 5 }));
    assert_eq!(reader.position(), 7);
}

#[test]
fn the_number_of_a_line_too_long_counts_the_lines_before_it() {
    let mut reader = Cursor::new(&b"\nab\n123456\n"[..]);
    let mut lines = Lines::new(&mut reader, 5);
    assert_eq!(lines.next().unwrap(), line(2, "ab"));
    let fault = lines.next().unwrap_err();
    assert!(matches!(fault, LineFault::TooLong { number: 3, max: 5 }));
}

/// A reader that fails.
struct Failing;

impl Read for Failing {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("the reader failed"))
    }
}

impl BufRead for Failing {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        Err(io::Error::other("the reader failed"))
    }

    fn consume(&mut self, _: usize) {}
}

#[test]
fn a_reader_that_fails_is_a_fault() {
    let fault = Lines::new(&mut Failing, 5).next().unwrap_err();
    assert!(
        matches!(&fault, LineFault::Io(error) if error.to_string() == "the reader failed"),
        "{fault:?}"
    );
}
