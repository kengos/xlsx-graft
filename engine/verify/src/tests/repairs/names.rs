//! What `verify` finds in a workbook whose defined names or tables are
//! named with `_xHHHH_` escapes (`R_x0061_te` is `Rate`): each name is
//! compared, checked and looked up with its escapes undone.

use super::{MAIN, TABLE, workbook, worksheet};
use crate::tests::{Book, WORKSHEET, check};
use xlsx_graft_diagnostics::{Diagnostic, Echo};

/// The workbook part.
const WB: &str = "/xl/workbook.xml";

/// A workbook of the sheet `S`, which defines each of `names` (for the
/// workbook, as `1`), holds each of `formulas` in a cell of column A, and
/// relates to a table part for each of `tables`, the attributes that name
/// the table. The table of part `n` has the `id` `n` and covers cells of
/// row `n` that no other table covers.
fn book(names: &[&str], formulas: &[&str], tables: &[&str]) -> Book {
    let sheet = "/xl/worksheets/sheet1.xml";
    let names: String = (names.iter())
        .map(|name| format!(r#"<definedName name="{name}">1</definedName>"#))
        .collect();
    let rows: String = (formulas.iter().zip(1..))
        .map(|(f, row)| format!(r#"<row r="{row}"><c r="A{row}"><f>{f}</f></c></row>"#))
        .collect();
    let mut book = (Book::new().main(
        "application/xml",
        &workbook(r#"<sheet name="S" sheetId="1" r:id="rId1"/>"#, &names),
    ))
    .part(
        sheet,
        WORKSHEET,
        &worksheet(&format!("<sheetData>{rows}</sheetData>")),
    )
    .rel(WB, "worksheet", sheet);
    for (attributes, n) in tables.iter().zip(1..) {
        let xml = format!(r#"<table xmlns="{MAIN}" id="{n}" {attributes} ref="C{n}:D{n}"/>"#);
        let part = format!("/xl/tables/table{n}.xml");
        book = (book.part(&part, TABLE, &xml)).rel(sheet, "table", &part);
    }
    book
}

/// `defined_name_duplicate` of `name`, replaced by the later `other`.
fn defined_twice(name: &str, other: &str) -> (Diagnostic, String) {
    (
        Diagnostic::DefinedNameDuplicate {
            name: Echo::new(name),
            other: Echo::new(other),
        },
        WB.to_owned(),
    )
}

/// `table_name_duplicate` of `name` at the part of table `n`: `other` is a
/// defined name when `defined_name` is true, else an earlier table's name.
fn table_twice(n: u32, name: &str, other: &str, defined_name: bool) -> (Diagnostic, String) {
    (
        Diagnostic::TableNameDuplicate {
            name: Echo::new(name),
            other: Echo::new(other),
            defined_name,
        },
        format!("/xl/tables/table{n}.xml"),
    )
}

#[test]
fn defined_names_that_are_one_name_with_the_escapes_undone_are_duplicates() {
    let found = check(book(&["R_x0061_te", "Rate"], &[], &[]));
    assert_eq!(found, [defined_twice("Rate", "Rate")]);
    let found = check(book(&["R_x0041_TE", "rate"], &[], &[]));
    assert_eq!(found, [defined_twice("RATE", "rate")]);
}

#[test]
fn tables_that_have_one_name_with_the_escapes_undone_are_duplicates() {
    let tables = [r#"displayName="S_x0061_les""#, r#"displayName="Sales""#];
    let found = check(book(&[], &[], &tables));
    assert_eq!(found, [table_twice(2, "Sales", "Sales", false)]);
}

#[test]
fn a_table_and_a_defined_name_are_compared_with_the_escapes_of_both_undone() {
    for (name, table) in [
        ("Sales", r#"displayName="S_x0061_les""#),
        ("S_x0061_les", r#"displayName="Sales""#),
    ] {
        let found = check(book(&[name], &[], &[table]));
        assert_eq!(
            found,
            [table_twice(1, "Sales", "Sales", true)],
            "{name} {table}"
        );
    }
}

#[test]
fn a_formula_finds_a_defined_name_written_with_an_escape() {
    for formula in ["Rate*2", "R_x0061_te*2"] {
        let found = check(book(&["R_x0061_te"], &[formula], &[]));
        assert_eq!(found, [], "{formula}");
    }
}

#[test]
fn a_formula_finds_a_table_whose_name_or_display_name_is_written_with_an_escape() {
    for table in [r#"name="S_x0061_les""#, r#"displayName="S_x0061_les""#] {
        let found = check(book(&[], &["Sales"], &[table]));
        assert_eq!(found, [], "{table}");
    }
}

#[test]
fn a_defined_name_is_checked_for_validity_with_its_escapes_undone() {
    let found = check(book(&["_x0031_x"], &[], &[]));
    assert_eq!(
        found,
        [(
            Diagnostic::DefinedNameInvalid {
                name: Echo::new("1x")
            },
            WB.to_owned(),
        )]
    );
}

#[test]
fn the_escapes_of_a_name_are_undone_once() {
    // `a_x005F_x0041_` is the name `a_x0041_`, not `aA`.
    let found = check(book(&["a_x005F_x0041_", "aA"], &[], &[]));
    assert_eq!(found, []);
}
