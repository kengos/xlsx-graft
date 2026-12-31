//! `SheetEdit::tables`: the tables of a sheet that have a header row,
//! each with its `ref` and the cells of its header rows, read from the root
//! `table` of each table part: the `headerRowCount` (absent or not a number:
//! 1; 0: no header row; clipped to the rows of the `ref`), the order of the
//! sheet's relationships, and that `merge` still refuses a range that
//! overlaps the `ref` of a table without a header row.

use super::{NS, R, SHEET, TABLE, package, part, r, sheet, zip};
use crate::WriteLimits;
use crate::sheet::{SheetEdit, SheetError};
use xlsx_graft_diagnostics::Diagnostics;

/// The edit of a sheet that has one table part for each text of `tables`, in
/// this order of relationships.
fn with_tables(tables: &[String]) -> SheetEdit {
    let relationships: String = (1..=tables.len())
        .map(|n| {
            format!(
                r#"<Relationship Id="rId{n}" Type="{R}/table" Target="../tables/table{n}.xml"/>"#
            )
        })
        .collect();
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#
    );
    let names: Vec<String> = (1..=tables.len())
        .map(|n| format!("xl/tables/table{n}.xml"))
        .collect();
    let mut extra = vec![("xl/worksheets/_rels/sheet1.xml.rels", "", rels.as_str())];
    extra.extend(
        (names.iter().zip(tables)).map(|(name, table)| (name.as_str(), TABLE, table.as_str())),
    );
    let xml = sheet("<sheetData/>");
    let mut package = package(zip(&[&xml], &extra));
    let mut diagnostics = Diagnostics::new();
    let edit = SheetEdit::open(
        &mut package,
        &part(SHEET),
        &WriteLimits::default(),
        &mut diagnostics,
    );
    assert!(diagnostics.records().is_empty());
    edit.unwrap().unwrap()
}

/// A table part whose root has the attributes `attributes`.
fn table(attributes: &str) -> String {
    format!(r#"<table xmlns="{NS}" {attributes}/>"#)
}

/// The `ref` and the header cells of each table with a header row of the
/// sheet that has the tables `tables`.
fn headers(tables: &[String]) -> Vec<(String, String)> {
    let edit = with_tables(tables);
    (edit.tables().iter())
        .filter_map(|found| Some((found.table.to_string(), found.header?.to_string())))
        .collect()
}

fn pair(table: &str, header: &str) -> (String, String) {
    (table.to_owned(), header.to_owned())
}

#[test]
fn a_table_with_no_headerrowcount_has_the_first_row_of_its_ref_as_its_header() {
    let got = headers(&[table(r#"ref="B2:C5""#)]);
    assert_eq!(got, [pair("B2:C5", "B2:C2")]);
}

#[test]
fn a_headerrowcount_of_0_is_a_table_with_no_header_row() {
    assert_eq!(headers(&[table(r#"ref="B2:C5" headerRowCount="0""#)]), []);
}

#[test]
fn a_headerrowcount_of_2_or_more_gives_that_many_rows_and_no_more_than_the_rows_of_the_ref() {
    for (count, header) in [
        ("1", "B2:C2"),
        ("2", "B2:C3"),
        ("3", "B2:C4"),
        ("4", "B2:C5"),
        ("5", "B2:C5"),
        ("1048576", "B2:C5"),
        ("4294967295", "B2:C5"),
    ] {
        let got = headers(&[table(&format!(r#"ref="B2:C5" headerRowCount="{count}""#))]);
        assert_eq!(got, [pair("B2:C5", header)], "{count}");
    }
}

#[test]
fn a_table_of_one_row_with_a_header_row_is_all_header() {
    let got = headers(&[table(r#"ref="B2:C2""#)]);
    assert_eq!(got, [pair("B2:C2", "B2:C2")]);
}

#[test]
fn a_headerrowcount_that_is_not_a_number_is_1_and_one_with_white_space_is_read() {
    for count in ["x", "", "-1", "1.5", "4294967296", "two"] {
        let got = headers(&[table(&format!(r#"ref="B2:C5" headerRowCount="{count}""#))]);
        assert_eq!(got, [pair("B2:C5", "B2:C2")], "{count:?}");
    }
    let got = headers(&[table(r#"ref="B2:C5" headerRowCount=" 2 ""#)]);
    assert_eq!(got, [pair("B2:C5", "B2:C3")]);
}

#[test]
fn a_table_with_no_ref_or_a_ref_that_is_not_a_range_has_no_header() {
    let got = headers(&[
        table(r#"headerRowCount="1""#),
        table(r#"ref="not a range""#),
        table(r#"ref="D4:E6" headerRowCount="2""#),
    ]);
    assert_eq!(got, [pair("D4:E6", "D4:E5")]);
}

#[test]
fn the_tables_with_a_header_row_are_in_the_order_of_the_relationships() {
    let got = headers(&[
        table(r#"ref="J10:K12""#),
        table(r#"ref="A1:B3" headerRowCount="0""#),
        table(r#"ref="D4:E6" headerRowCount="2""#),
        table(r#"ref="A20:A30""#),
    ]);
    assert_eq!(
        got,
        [
            pair("J10:K12", "J10:K10"),
            pair("D4:E6", "D4:E5"),
            pair("A20:A30", "A20:A20"),
        ]
    );
}

#[test]
fn only_the_headerrowcount_of_the_root_table_element_is_read() {
    let nested = format!(
        r#"<table xmlns="{NS}" ref="B2:C5"><table ref="J10:K12" headerRowCount="0"/></table>"#
    );
    assert_eq!(headers(&[nested]), [pair("B2:C5", "B2:C2")]);
    let other_root = format!(r#"<other xmlns="{NS}" ref="B2:C5" headerRowCount="2"/>"#);
    assert_eq!(headers(&[other_root]), []);
}

#[test]
fn a_table_with_no_header_row_still_refuses_a_merge_that_overlaps_its_ref() {
    let mut edit = with_tables(&[table(r#"ref="J10:K12" headerRowCount="0""#)]);
    assert_eq!(
        edit.merge(r("K12:L13")),
        Err(SheetError::MergeTable {
            range: r("K12:L13"),
            table: r("J10:K12"),
        })
    );
    // A range of the header rows of a table that has them is refused too.
    let mut edit = with_tables(&[table(r#"ref="J10:K12""#)]);
    assert_eq!(
        edit.merge(r("J10:K10")),
        Err(SheetError::MergeTable {
            range: r("J10:K10"),
            table: r("J10:K12"),
        })
    );
}

#[test]
fn the_ranges_of_later_calls_are_compared_with_the_range_a_table_is_given() {
    let mut edit = with_tables(&[table(r#"ref="A1:B9""#), table(r#"ref="D1:E3""#)]);
    edit.set_table_range(0, r("A1:B3"));
    // There is no third table.
    edit.set_table_range(2, r("G1:H3"));
    let ranges: Vec<String> = (edit.tables().iter())
        .map(|found| found.table.to_string())
        .collect();
    assert_eq!(ranges, ["A1:B3", "D1:E3"]);
    edit.merge(r("A4:B4")).unwrap();
    edit.merge(r("G1:H1")).unwrap();
    edit.set_auto_filter(Some(r("A5:B9"))).unwrap();
    let (range, table) = (r("A3:C3"), r("A1:B3"));
    assert_eq!(
        edit.merge(range),
        Err(SheetError::MergeTable { range, table })
    );
    assert_eq!(
        edit.set_auto_filter(Some(range)),
        Err(SheetError::AutoFilterTable { range, table })
    );
}
