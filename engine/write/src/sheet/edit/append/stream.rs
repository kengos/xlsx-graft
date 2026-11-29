//! Writes the appended rows into a part whose root has a prefix: the rows come
//! from `RowsWriter`, which writes no prefix, so each element name gets the
//! root's prefix as the bytes are copied to the part. Every `<` in the rows
//! starts a start tag, an end tag or an empty-element tag: `RowsWriter` writes
//! the text of a `<t>` with `<` as `&lt;`, the content of a `<v>` (a number, a
//! boolean's `0` or `1`, an error value or a shared string index) and the
//! attribute values (`r`, `s`, `t`, `xml:space`) hold no `<`, and it writes
//! no comment, CDATA section or processing instruction. The rows are an
//! element sequence, not a document (an XML reader refuses a second root), so
//! the bytes are rewritten as they stream, holding nothing between writes but
//! whether the last byte was a `<`.

use crate::SpooledRows;
use crate::error::WriteError;
use std::io::{self, Write};

/// A writer that puts `prefix` after each `<` and each `</` written to it.
struct Prefixed<'a> {
    out: &'a mut dyn Write,
    prefix: &'a str,
    /// Whether the last byte written was a `<`, whose name is not yet
    /// written.
    after_open: bool,
}

impl Write for Prefixed<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut start = 0;
        for (at, &byte) in buf.iter().enumerate() {
            if self.after_open {
                // The name starts at `at`, or after the `/` of an end tag.
                let name = at + usize::from(byte == b'/');
                self.out.write_all(&buf[start..name])?;
                self.out.write_all(self.prefix.as_bytes())?;
                start = name;
            }
            self.after_open = byte == b'<';
        }
        self.out.write_all(&buf[start..])?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Writes `rows` to `out` with each element named with `prefix` (the root's
/// prefix and `:`, or `""` for none, which writes the rows as they are).
///
/// # Errors
///
/// As [`SpooledRows::write_sheet_data`].
pub(in crate::sheet::edit) fn write(
    rows: &mut SpooledRows,
    out: &mut dyn Write,
    prefix: &str,
) -> Result<(), WriteError> {
    if prefix.is_empty() {
        return rows.write_sheet_data(out);
    }
    let mut prefixed = Prefixed {
        out,
        prefix,
        after_open: false,
    };
    rows.write_sheet_data(&mut prefixed)
}

#[cfg(test)]
mod tests {
    use super::Prefixed;
    use std::io::Write;

    const TEXT: &[u8] = br#"<row r="1"><c r="A1"><is><t>a&lt;b</t></is></c><c r="B1"/></row>"#;
    const EXPECTED: &str =
        r#"<x:row r="1"><x:c r="A1"><x:is><x:t>a&lt;b</x:t></x:is></x:c><x:c r="B1"/></x:row>"#;

    /// `TEXT` written in pieces of `size` bytes.
    fn pieces(size: usize) -> String {
        let mut out = Vec::new();
        let mut prefixed = Prefixed {
            out: &mut out,
            prefix: "x:",
            after_open: false,
        };
        for piece in TEXT.chunks(size) {
            prefixed.write_all(piece).unwrap();
        }
        prefixed.flush().unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn the_prefix_is_written_after_each_lt_and_lt_slash_however_the_input_is_split_into_writes() {
        // Sizes that end a piece on a `<`, on a `/` and inside a name.
        for size in [1, 2, 3, 5, 7, 11, TEXT.len()] {
            assert_eq!(pieces(size), EXPECTED, "{size}");
        }
    }

    /// A writer that counts its flushes.
    struct Flushes(u32);

    impl Write for Flushes {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.0 += 1;
            Ok(())
        }
    }

    #[test]
    fn flush_calls_flush_of_the_inner_writer() {
        let mut out = Flushes(0);
        let mut prefixed = Prefixed {
            out: &mut out,
            prefix: "x:",
            after_open: false,
        };
        prefixed.write_all(b"<a/>").unwrap();
        prefixed.flush().unwrap();
        assert_eq!(out.0, 1);
    }
}
