//! A workbook or a path that cannot be read, and a workbook part that can be
//! read when the workbook is opened and not when its defined names are read.

use super::{defined, to_json, view_of, workbook, workbook_part};
use crate::defined_names::{DefinedNamesRequest, NameText, defined_names, defined_names_path};
use crate::policy::limits::HostLimits;
use crate::support::FIXTURES;
use serde_json::{Value, json};
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

/// Every defined name, its names exact.
const REQUEST: DefinedNamesRequest<'static> = DefinedNamesRequest {
    name: None,
    text: NameText::Exact,
};

/// The bytes of a workbook. `second` says what the second read of its
/// workbook part returns.
struct Changing {
    bytes: Cursor<Vec<u8>>,
    /// Where the data of the workbook part starts.
    part: u64,
    reads: u32,
    second: Second,
}

/// What the second read of the workbook part returns.
#[derive(Clone, Copy)]
enum Second {
    /// The same bytes as the first read returns.
    Same,
    /// The read returns an error.
    Fails,
    /// The first byte returned is changed to `x`.
    Changed,
}

impl Read for Changing {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let at = self.bytes.position();
        if at == self.part {
            self.reads += 1;
        }
        let changed = at == self.part && self.reads > 1 && !matches!(self.second, Second::Same);
        if changed && matches!(self.second, Second::Fails) {
            return Err(io::Error::other("gone"));
        }
        let read = self.bytes.read(out)?;
        if changed && let Some(first) = out.first_mut() {
            *first = b'x';
        }
        Ok(read)
    }
}

impl Seek for Changing {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.bytes.seek(to)
    }
}

/// The view of a workbook of one name. `second` says what the second read of
/// its workbook part returns.
fn changed(second: Second) -> Value {
    let names = defined("A", "1");
    let bytes = workbook(&["Data"], &names);
    let part = workbook_part(&["Data"], &names);
    let at = bytes
        .windows(part.len())
        .position(|window| window == part.as_bytes())
        .unwrap();
    let reader = Changing {
        bytes: Cursor::new(bytes),
        part: at as u64,
        reads: 0,
        second,
    };
    to_json(&defined_names(reader, &REQUEST, &HostLimits::default()))
}

#[test]
fn a_part_read_a_second_time_without_a_change_lists_its_names() {
    let value = changed(Second::Same);
    assert_eq!(value["error"], Value::Null);
    assert_eq!(
        value["definedNames"],
        json!([{ "name": "A", "scope": null, "sheetIndex": null, "formula": "1", "hidden": false }])
    );
}

#[test]
fn a_part_that_cannot_be_read_again_lists_no_name_and_says_so() {
    let value = changed(Second::Changed);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], "workbook_unreadable");
    assert_eq!(value["definedNames"], json!([]));
    assert_eq!(value["truncated"], false);
    assert!(!value["diagnostics"].as_array().unwrap().is_empty());
}

#[test]
fn an_io_error_of_the_second_read_is_an_io_error_of_the_view() {
    let value = changed(Second::Fails);
    assert_eq!(value["error"]["code"], "io");
    assert_eq!(
        value["error"]["message"],
        "the package could not be read: gone"
    );
    assert_eq!(value["definedNames"], json!([]));
    assert_eq!(value["truncated"], false);
}

#[test]
fn a_workbook_that_cannot_be_opened_lists_no_name() {
    let view = view_of(
        b"not a zip".to_vec(),
        None,
        NameText::Exact,
        &HostLimits::default(),
    );
    let value = to_json(&view);
    assert_eq!(value["error"]["code"], "workbook_unreadable");
    assert_eq!(value["definedNames"], json!([]));
}

#[test]
fn a_path_is_opened_when_it_is_a_regular_file() {
    let limits = HostLimits::default();
    let fixture = format!("{FIXTURES}/formulas.xlsx");
    let view = defined_names_path(Path::new(&fixture), &REQUEST, &limits);
    assert_eq!(
        to_json(&view)["definedNames"],
        json!([
            { "name": "MyLambda", "scope": null, "sheetIndex": null, "formula": "_xlfn.LAMBDA(_xlpm.x,_xlpm.x*2)", "hidden": false },
            { "name": "Rate", "scope": null, "sheetIndex": null, "formula": "Sheet1!$A$1", "hidden": false },
        ])
    );
    let view = defined_names_path(Path::new(FIXTURES), &REQUEST, &limits);
    assert_eq!(to_json(&view)["error"]["code"], "io");
}
