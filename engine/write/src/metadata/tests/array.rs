//! `DynamicArray` on its own: `open` reads the number from the package and
//! changes nothing, and `apply` gives the edit the part, or the entries it
//! lacks, when the edit is finished.

use super::{Book, entry, excel_part, fixture, package, raw, run};
use crate::metadata::DynamicArray;
use crate::{PackageEdit, WriteLimits};
use std::num::NonZeroU32;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_spool::MemorySpools;

/// The number of `DynamicArray::open` on the zip `bytes`, and the zip written
/// after `apply` when `applied`, or after an edit that did not apply it.
fn opened(bytes: Vec<u8>, applied: bool) -> (NonZeroU32, Vec<u8>) {
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let mut package = package(bytes);
    let array = DynamicArray::open(&mut package, &limits, &mut diagnostics)
        .unwrap()
        .unwrap();
    let number = array.number();
    let mut edit = PackageEdit::new(package);
    if applied {
        array.apply(&mut edit).unwrap();
    }
    let written = edit.finish(Vec::new(), &mut MemorySpools, &limits, &mut diagnostics);
    (number, written.unwrap().unwrap())
}

#[test]
fn a_workbook_with_no_metadata_part_is_numbered_1_and_given_the_part_only_by_apply() {
    let (number, bytes) = opened(Book::bare().zip(), false);
    assert_eq!(number.get(), 1);
    assert_eq!(entry(&bytes, "xl/metadata.xml"), None);
    let (number, bytes) = opened(Book::bare().zip(), true);
    assert_eq!(number.get(), 1);
    assert_eq!(entry(&bytes, "xl/metadata.xml").unwrap(), excel_part());
}

#[test]
fn a_part_that_holds_what_is_needed_is_copied_by_apply() {
    let bytes = fixture("dynamic-array.xlsx");
    let (number, written) = opened(bytes.clone(), true);
    assert_eq!(number.get(), 1);
    assert_eq!(
        raw(&written, "xl/metadata.xml"),
        raw(&bytes, "xl/metadata.xml")
    );
}

#[test]
fn a_part_that_lacks_entries_is_written_again_by_apply_as_dynamic_array_writes_it() {
    let bytes = fixture("formulas.xlsx");
    let given = run(bytes.clone());
    let (number, untouched) = opened(bytes.clone(), false);
    assert_eq!(Some(number), given.number);
    assert_eq!(
        entry(&untouched, "xl/metadata.xml"),
        entry(&bytes, "xl/metadata.xml")
    );
    let (_, written) = opened(bytes, true);
    assert_eq!(
        entry(&written, "xl/metadata.xml"),
        given.part("xl/metadata.xml")
    );
}
