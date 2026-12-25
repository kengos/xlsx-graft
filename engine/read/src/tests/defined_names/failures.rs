//! A callback that stops, and a second read of the workbook part that
//! fails.

use super::{Item, NS, R, open, package, plain};
use crate::tests::{open_poisoned, seen};
use crate::{Book, ReadError, ReadLimits, defined_names};
use std::cell::Cell;
use std::ops::{ControlFlow, Range};
use std::rc::Rc;
use xlsx_graft_diagnostics::{Diagnostic, Diagnostics, Limit, Location};
use xlsx_graft_package::PackageError;

/// Two names, `a` and `b`, after the sheets.
const BODY: &str = concat!(
    "<definedNames>",
    r#"<definedName name="a">1</definedName>"#,
    r#"<definedName name="b">2</definedName>"#,
    "</definedNames>",
);

/// Where the data of the workbook part's entry stands in the zip of
/// `items`.
fn workbook_data(items: Vec<Item>) -> Range<u64> {
    let package = open_poisoned(items, &mut Diagnostics::new(), Rc::default());
    let entry = package.part("/xl/workbook.xml").unwrap().entry();
    package.archive().entries()[entry].data_range()
}

#[test]
fn a_callback_that_breaks_gets_no_further_name() {
    for body in [
        BODY,
        r#"<definedNames><definedName name="a"/><definedName name="b"/></definedNames>"#,
    ] {
        let book = open(package(NS, R, body), Rc::default(), Rc::default());
        let mut diagnostics = Diagnostics::new();
        let mut names = Vec::new();
        let read = book.defined_names(Limit::default_of(10), &mut diagnostics, &mut |name| {
            names.push(name.name);
            ControlFlow::Break(())
        });
        assert!(read.unwrap(), "{body}");
        assert_eq!(names, vec!["a".to_owned()], "{body}");
        assert_eq!(seen(diagnostics), vec![], "{body}");
    }
}

#[test]
fn a_host_failure_reading_the_part_again_is_an_error() {
    let items = package(NS, R, BODY);
    let data = workbook_data(items.clone());
    let poisoned = Rc::new(Cell::new((0, 0)));
    let book = open(items, Rc::clone(&poisoned), Rc::default());
    poisoned.set((data.start, data.end + 1));
    let mut passed = 0;
    let read = book.defined_names(Limit::default_of(10), &mut Diagnostics::new(), &mut |_| {
        passed += 1;
        ControlFlow::Continue(())
    });
    assert!(
        matches!(read, Err(ReadError::Package(PackageError::Io(_)))),
        "{read:?}"
    );
    assert_eq!(passed, 0);
}

#[test]
fn a_part_damaged_after_the_book_was_opened_is_not_read() {
    let items = package(NS, R, BODY);
    let data = workbook_data(items.clone());
    let changed = Rc::new(Cell::new(None));
    let book: Book<_> = open(items, Rc::default(), Rc::clone(&changed));
    // A digit of the first formula.
    let at = data.end
        - "1</definedName><definedName name=\"b\">2</definedName></definedNames></workbook>".len()
            as u64;
    changed.set(Some(at));
    let mut diagnostics = Diagnostics::new();
    let mut passed = 0;
    let read = book.defined_names(Limit::default_of(10), &mut diagnostics, &mut |_| {
        passed += 1;
        ControlFlow::Continue(())
    });
    assert!(!read.unwrap());
    assert_eq!(passed, 0);
    let seen = seen(diagnostics);
    assert!(
        matches!(&seen[..], [(Diagnostic::ZipCrcMismatch { .. }, place)] if place == "xl/workbook.xml"),
        "{seen:?}"
    );
}

/// `walk` refuses bytes that are not XML. `defined_names` cannot pass such
/// bytes to it: a part changed after the book was opened fails its CRC-32
/// check first.
#[test]
fn bytes_that_stop_being_xml_are_reported_at_the_part() {
    let xml = format!(
        r#"<workbook xmlns="{NS}"><definedNames><definedName name="a">1</definedName></x>"#
    );
    let mut diagnostics = Diagnostics::new();
    let mut passed = Vec::new();
    let read = defined_names::walk(
        xml.as_bytes(),
        &ReadLimits::default().xml,
        100,
        Location::default().with_part("/xl/workbook.xml"),
        &mut diagnostics,
        &mut |name| {
            passed.push(name);
            ControlFlow::Continue(())
        },
    );
    assert!(!read);
    assert_eq!(passed, vec![plain("a", "1")]);
    let seen = seen(diagnostics);
    assert!(
        matches!(&seen[..], [(Diagnostic::XmlMalformed { .. }, place)] if place == "/xl/workbook.xml"),
        "{seen:?}"
    );
}

/// `walk` passes nothing for a root that is not a SpreadsheetML `workbook`,
/// which opening a book refuses before `defined_names` can be called.
#[test]
fn a_root_that_is_no_spreadsheetml_workbook_names_nothing() {
    let body = r#"<definedNames><definedName name="a">1</definedName></definedNames>"#;
    for xml in [
        format!("<workbook>{body}</workbook>"),
        format!(
            r#"<workbook><definedNames xmlns="{NS}"><definedName name="a">1</definedName></definedNames></workbook>"#
        ),
        format!(r#"<sst xmlns="{NS}">{body}</sst>"#),
    ] {
        let mut passed = Vec::new();
        let read = defined_names::walk(
            xml.as_bytes(),
            &ReadLimits::default().xml,
            100,
            Location::default(),
            &mut Diagnostics::new(),
            &mut |name| {
                passed.push(name);
                ControlFlow::Continue(())
            },
        );
        assert!(read, "{xml}");
        assert_eq!(passed, vec![], "{xml}");
    }
}
