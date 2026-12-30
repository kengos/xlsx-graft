//! The defined names `Book::defined_names` passes to its callback, and the
//! helpers the files under `defined_names/` share.

mod failures;
mod formulas;
mod reading;

use super::zip::Item;
use super::{NS, OFFICE_DOCUMENT, Reader, STRICT_NS, Seen, content_types, rel, rels, seen, zip};
use crate::{Book, DefinedName, FormulaText, NameScope, ReadLimits};
use std::cell::Cell;
use std::io::Cursor;
use std::ops::ControlFlow;
use std::rc::Rc;
use xlsx_graft_diagnostics::{Diagnostics, Limit};
use xlsx_graft_package::Limits;
use xlsx_graft_spool::MemorySpools;

/// The Transitional relationships namespace, of `r:id`.
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// The Strict relationships namespace, of `r:id`.
const STRICT_R: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";

/// A package whose `workbook` in the namespace `ns`, `r` bound to `r`,
/// lists one worksheet and then holds `body`.
fn package(ns: &str, r: &str, body: &str) -> Vec<Item> {
    let xml = format!(
        r#"<workbook xmlns="{ns}" xmlns:r="{r}"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets>{body}</workbook>"#
    );
    let worksheet = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    vec![
        content_types(),
        rels(
            "_rels/.rels",
            &rel("rId1", OFFICE_DOCUMENT, "xl/workbook.xml"),
        ),
        Item::stored("xl/workbook.xml", xml.as_bytes()),
        rels(
            "xl/_rels/workbook.xml.rels",
            &rel("rId1", worksheet, "worksheets/sheet1.xml"),
        ),
        Item::stored("xl/worksheets/sheet1.xml", b"<worksheet/>"),
    ]
}

/// The book of `items`, its reader failing and changing bytes as `reader`
/// says, which must open without a diagnostic.
fn open(
    items: Vec<Item>,
    poisoned: Rc<Cell<(u64, u64)>>,
    changed: Rc<Cell<Option<u64>>>,
) -> Book<Reader> {
    let reader = Reader {
        inner: Cursor::new(zip::build(items)),
        poisoned,
        changed,
    };
    let mut diagnostics = Diagnostics::new();
    let book = Book::open(
        reader,
        &Limits::default(),
        &ReadLimits::default(),
        &mut MemorySpools,
        &mut diagnostics,
    );
    assert_eq!(seen(diagnostics), vec![]);
    book.unwrap().unwrap()
}

/// What `defined_names` returns for the book of `items` with formulas of at
/// most `max` bytes, the names it passed, and what it reported.
fn read_with(items: Vec<Item>, max: u64) -> (bool, Vec<DefinedName>, Seen) {
    let book = open(items, Rc::default(), Rc::default());
    let mut diagnostics = Diagnostics::new();
    let mut names = Vec::new();
    let read = book.defined_names(Limit::default_of(max), &mut diagnostics, &mut |name| {
        names.push(name);
        ControlFlow::Continue(())
    });
    (read.unwrap(), names, seen(diagnostics))
}

/// The names of a Transitional workbook holding `body` after its sheets,
/// which must be read without a diagnostic, formulas of at most 100 bytes.
fn names(body: &str) -> Vec<DefinedName> {
    let (read, names, seen) = read_with(package(NS, R, body), 100);
    assert!(read, "{body}");
    assert_eq!(seen, vec![], "{body}");
    names
}

/// A visible name of the workbook whose formula is `formula`.
fn plain(name: &str, formula: &str) -> DefinedName {
    DefinedName {
        name: name.to_owned(),
        scope: NameScope::Book,
        formula: Some(FormulaText::Whole(formula.to_owned())),
        hidden: false,
    }
}
