//! The tables a worksheet of the workbook had when `appendRows` ops add rows
//! under them, end to end through the public functions: the whole table part
//! once it covers the rows, and for each condition that keeps a table from
//! following, that its part is the bytes it was. The session succeeds in each
//! case, and the workbook it writes is verified by it.

use super::add_table::add;
use super::existing_cells::{MODIFIED, OPEN, calc_pr, entry, run};
use super::existing_headers::workbook_of;
use super::existing_rows::{FULL_CALC, NS, append, cell, clear, op, part};
use crate::support::zip_names;
use serde_json::Value;

pub(super) const FIRST: &str = "xl/tables/table1.xml";

/// The table part `number` over `range`: with `attributes` on its root, a
/// filter with a condition and a sort, columns with ids that are not their
/// positions, and a calculated column.
pub(super) fn table(number: usize, range: &str, attributes: &str) -> String {
    let columns = (1..=3).map(|column| {
        let id = column * 10;
        format!(r#"<tableColumn id="{id}" name="c{column}"><calculatedColumnFormula>{id}</calculatedColumnFormula></tableColumn>"#)
    });
    let columns: String = columns.collect();
    format!(
        r#"<table xmlns="{NS}" id="{number}" name="T{number}" displayName="T{number}" ref="{range}"{attributes}><autoFilter ref="{range}"><filterColumn colId="0"><filters><filter val="1"/></filters></filterColumn></autoFilter><sortState ref="{range}"><sortCondition ref="{range}"/></sortState><tableColumns count="3">{columns}</tableColumns></table>"#
    )
}

/// The table part `number` with no `ref`, and with one that is not a range.
pub(super) fn no_range(number: usize) -> [String; 3] {
    let given = |range: &str| table(number, range, "");
    let left_out = given("H1:H3").replacen(r#" ref="H1:H3""#, "", 1);
    [left_out, given("zz"), given("$H$1:$H$3")]
}

/// The part `before` with the range `range` as the `ref` of the table and of
/// its filter.
fn grown(before: &str, from: &str, to: &str) -> String {
    let (from, to) = (format!(r#"ref="{from}""#), format!(r#"ref="{to}""#));
    before.replacen(&from, &to, 2)
}

/// A worksheet whose rows 1 to `last` have a number in the columns A to C,
/// with `after` after its `sheetData`.
pub(super) fn sheet(last: u32, after: &str) -> String {
    let rows: String = (1..=last)
        .map(|row| {
            let cells =
                ["A", "B", "C"].map(|column| format!(r#"<c r="{column}{row}"><v>1</v></c>"#));
            format!(r#"<row r="{row}">{}</row>"#, cells.concat())
        })
        .collect();
    part(&format!("<sheetData>{rows}</sheetData>{after}"))
}

/// The bytes of the workbook that the ops `lines` make of `input`.
pub(super) fn after(lines: &[&str], input: &[u8]) -> Vec<u8> {
    let lines: Vec<&str> = [&[OPEN], lines, &[MODIFIED]].concat();
    let (report, bytes) = run(&lines, input);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["diagnostics"], Value::Array(Vec::new()), "{report}");
    bytes.unwrap()
}

/// The part of the one table `xml` of the sheet `ledger` after `lines`.
pub(super) fn table_after(ledger: &str, xml: &str, lines: &[&str]) -> String {
    let input = workbook_of(ledger, &[xml.to_owned()], &[]);
    entry(&after(lines, &input), FIRST)
}

/// `appendRows` of `count` rows of the numbers 1, 2 and 3.
fn rows(count: usize) -> String {
    append(&format!(
        "[{}]",
        vec![r#"{"cells":[1,2,3]}"#; count].join(",")
    ))
}

#[test]
fn a_table_covers_the_rows_appended_under_it_and_nothing_else_in_its_part_changes() {
    let before = table(1, "A1:C3", "");
    let input = workbook_of(&sheet(3, ""), std::slice::from_ref(&before), &[]);
    let bytes = after(&[&rows(2)], &input);
    assert_eq!(entry(&bytes, FIRST), grown(&before, "A1:C3", "A1:C5"));
    assert_eq!(calc_pr(&bytes).as_deref(), Some(FULL_CALC));
    // The other parts that changed are those that `appendRows` changes.
    let changed: Vec<String> = (zip_names(&input).into_iter())
        .filter(|name| entry(&input, name) != entry(&bytes, name))
        .filter(|name| !name.contains("rels") && !name.contains("Types"))
        .collect();
    assert_eq!(
        changed,
        ["xl/workbook.xml", "xl/worksheets/sheet1.xml", FIRST]
    );
}

#[test]
fn the_rows_of_several_ops_are_covered_to_the_last_row_with_a_cell() {
    let before = table(1, "A1:C3", "");
    let tall = append(r#"[{"cells":[1]},{"cells":[],"height":30}]"#);
    // Rows 4 to 5, then 6 and 7, of which 7 has a height and no cell.
    let got = table_after(&sheet(3, ""), &before, &[&rows(2), &tall]);
    assert_eq!(got, grown(&before, "A1:C3", "A1:C6"));
    // A format alone is a cell.
    let styled = append(r#"[{"cells":[1]},{"cells":[{"style":"Bold"}]}]"#);
    let got = table_after(
        &sheet(3, ""),
        &before,
        &[super::existing_cells::BOLD, &styled],
    );
    assert_eq!(got, grown(&before, "A1:C3", "A1:C5"));
}

#[test]
fn an_empty_table_covers_the_first_rows_and_no_longer_shows_its_insert_row() {
    let empty = |insert: &str, range: &str| table(1, "A1:C2", insert).replace("A1:C2", range);
    let before = empty(r#" insertRow="1""#, "A1:C2");
    let got = table_after(&sheet(1, ""), &before, &[&rows(3)]);
    assert_eq!(got, grown(&empty("", "A1:C2"), "A1:C2", "A1:C4"));
    // One row fills the row the table shows: its `ref` stays.
    let got = table_after(&sheet(1, ""), &before, &[&rows(1)]);
    assert_eq!(got, empty("", "A1:C2"));
    // A row with no cell in its columns leaves the part as it is.
    let beside = append(r#"[{"cells":[null,null,null,5]}]"#);
    assert_eq!(table_after(&sheet(1, ""), &before, &[&beside]), before);
}

#[test]
fn a_table_with_no_header_row_covers_the_rows_from_the_first_of_its_ref() {
    let attributes = r#" headerRowCount="0""#;
    let before = table(1, "A1:C3", attributes);
    let got = table_after(&sheet(3, ""), &before, &[&rows(1)]);
    assert_eq!(got, grown(&before, "A1:C3", "A1:C4"));
    // On a sheet with no row, the first row appended is the first of the table.
    let before = table(1, "A1:C1", attributes);
    let got = table_after(&sheet(0, ""), &before, &[&rows(2)]);
    assert_eq!(got, grown(&before, "A1:C1", "A1:C2"));
}

#[test]
fn a_strict_part_with_a_prefix_on_its_root_is_covered_too() {
    let strict = "http://purl.oclc.org/ooxml/spreadsheetml/main";
    let xml = |range: &str| {
        format!(
            r#"<x:table xmlns:x="{strict}" id="1" name="T1" displayName="T1" ref="{range}"><x:autoFilter ref="{range}"/><x:tableColumns count="3"><x:tableColumn id="1" name="a"/><x:tableColumn id="2" name="b"/><x:tableColumn id="3" name="c"/></x:tableColumns></x:table>"#
        )
    };
    let got = table_after(&sheet(3, ""), &xml("A1:C3"), &[&rows(1)]);
    assert_eq!(got, xml("A1:C4"));
}

#[test]
fn each_condition_that_does_not_hold_leaves_the_part_as_it_is() {
    let wrapped = |body: &str| {
        format!(
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Fallback>{body}</mc:Fallback></mc:AlternateContent>"#
        )
    };
    let merges = r#"<mergeCells count="1"><mergeCell ref="C5:D6"/></mergeCells>"#;
    let two = rows(2);
    let two = two.as_str();
    let beside = append(r#"[{"cells":[null,null,null,1]}]"#);
    let array = append(r#"[{"cells":[1,{"formula":"D1:E1","array":"B4:C4"}]}]"#);
    let spill = append(r#"[{"cells":[1,{"formula":"SEQUENCE(3)"}]}]"#);
    let filter = op("autoFilter", "Ledger", r#","range":"C5:F9""#);
    let merge = op("merge", "Ledger", r#","range":"A5:C5""#);
    let below = add(
        "Ledger",
        r#""at":"B9","name":"New","columns":["x"],"lastRow":10"#,
    );
    let sheet_3 = |after: &str| sheet(3, after);
    let cases: Vec<(&str, String, &str, Vec<&str>)> = vec![
        // The rows are not next to the table: the sheet has a row 4 with a
        // format alone.
        (
            "a gap",
            sheet(3, "").replace(
                "</sheetData>",
                r#"<row r="4" s="1" customFormat="1"/></sheetData>"#,
            ),
            "",
            vec![two],
        ),
        (
            "a totals row",
            sheet_3(""),
            r#" totalsRowCount="1""#,
            vec![two],
        ),
        (
            "a query",
            sheet_3(""),
            r#" tableType="queryTable""#,
            vec![two],
        ),
        ("an XML map", sheet_3(""), r#" tableType="xml""#, vec![two]),
        ("no cell in a column", sheet_3(""), "", vec![&beside]),
        ("a merged range of the part", sheet_3(merges), "", vec![two]),
        ("a merge op", sheet_3(""), "", vec![two, &merge]),
        (
            "the filter of the part",
            sheet_3(r#"<autoFilter ref="C5:D9"/>"#),
            "",
            vec![two],
        ),
        ("an autoFilter op", sheet_3(""), "", vec![&filter, two]),
        ("an array formula", sheet_3(""), "", vec![&array]),
        ("a formula that spills", sheet_3(""), "", vec![&spill]),
        (
            "a filter in a wrapper",
            sheet_3(&wrapped(r#"<autoFilter ref="Z1:Z2"/>"#)),
            "",
            vec![two],
        ),
        (
            "merged ranges in a wrapper",
            sheet_3(&wrapped(merges)),
            "",
            vec![two],
        ),
        (
            "rows in a wrapper",
            sheet_3("").replace("</sheetData>", &format!("{}</sheetData>", wrapped(""))),
            "",
            vec![two],
        ),
        // The header of a table added is above the rows appended, so a table
        // added is never in the rows a table grows over, but its header is a gap.
        (
            "the header of a table added",
            sheet(8, ""),
            "",
            vec![&below, two],
        ),
    ];
    for (name, ledger, attributes, lines) in cases {
        let range = if name == "the header of a table added" {
            "A1:C8"
        } else {
            "A1:C3"
        };
        let before = table(1, range, attributes);
        assert_eq!(table_after(&ledger, &before, &lines), before, "{name}");
    }
}

#[test]
fn a_table_beside_a_part_that_gives_no_range_stays_as_it_is() {
    let before = table(1, "A1:C3", "");
    for other in no_range(2) {
        let tables = [before.clone(), other];
        let bytes = after(&[&rows(1)], &workbook_of(&sheet(3, ""), &tables, &[]));
        let got = [FIRST, "xl/tables/table2.xml"].map(|part| entry(&bytes, part));
        assert_eq!(got, tables);
    }
}

#[test]
fn a_table_whose_filter_is_in_a_wrapper_stays_and_one_with_an_icon_filter_follows() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let xml = table(1, "A1:C3", &format!(r#" xmlns:mc="{mc}""#));
    let wrap = |xml: &str, from: &str, to: &str| {
        let start =
            format!(r#"<mc:AlternateContent><mc:Choice Requires="x14" xmlns:x14="urn:x14">{from}"#);
        let end = format!("{to}</mc:Choice></mc:AlternateContent>");
        xml.replacen(from, &start, 1).replacen(to, &end, 1)
    };
    let around = wrap(&xml, "<autoFilter", "</autoFilter>");
    assert_eq!(table_after(&sheet(3, ""), &around, &[&rows(1)]), around);
    let icon = wrap(&xml, "<filters>", "</filters>");
    let got = table_after(&sheet(3, ""), &icon, &[&rows(1)]);
    assert_eq!(got, grown(&icon, "A1:C3", "A1:C4"));
}

/// The parts of the tables over `ranges` after `lines`, on the sheet `ledger`:
/// whether each is as it was, or its new range.
fn ranges_after(ledger: &str, ranges: &[&str], lines: &[&str]) -> Vec<String> {
    let tables: Vec<String> = (ranges.iter().zip(1..))
        .map(|(range, number)| table(number, range, ""))
        .collect();
    let bytes = after(lines, &workbook_of(ledger, &tables, &[]));
    (tables.iter().zip(ranges).zip(1..))
        .map(|((before, range), number)| {
            let got = entry(&bytes, &format!("xl/tables/table{number}.xml"));
            let (_, rest) = got.split_once(r#" ref=""#).unwrap();
            let new = rest.split_once('"').unwrap().0.to_owned();
            assert_eq!(got, grown(before, range, &new));
            new
        })
        .collect()
}

#[test]
fn each_table_of_a_sheet_follows_on_its_own() {
    let sheet = sheet(3, "");
    let both = ["A1:B3", "D1:E3"];
    // Cells in the columns A and G alone.
    let apart = append(r#"[{"cells":[1,null,null,null,null,null,1]}]"#);
    assert_eq!(ranges_after(&sheet, &both, &[&apart]), ["A1:B4", "D1:E3"]);
    let all = append(r#"[{"cells":[1,2,3,4,5]}]"#);
    assert_eq!(ranges_after(&sheet, &both, &[&all]), ["A1:B4", "D1:E4"]);
    // An array formula in a column of the second alone.
    let array = append(r#"[{"cells":[1,2,3,null,{"formula":"A1:A2","array":"E4:E4"}]}]"#);
    let got = ranges_after(&sheet, &["A1:C3", "E1:F3"], &[&array]);
    assert_eq!(got, ["A1:C4", "E1:F3"]);
    // One above another, and one that ends above the last row.
    let above = ["A1:C2", "A3:C3", "E1:F2"];
    let got = ranges_after(&sheet, &above, &[&all]);
    assert_eq!(got, ["A1:C2", "A3:C4", "E1:F2"]);
}

#[test]
fn a_formula_beside_the_table_and_one_that_does_not_spill_do_not_stop_it() {
    let formulas = append(
        r#"[{"cells":[{"formula":"SUM(B1:B2)"},2,3,{"formula":"SEQUENCE(3)"},{"formula":"A1:A2","array":"E4:F4"}]}]"#,
    );
    assert_eq!(
        ranges_after(&sheet(3, ""), &["A1:C3"], &[&formulas]),
        ["A1:C4"]
    );
}

#[test]
fn a_note_merged_under_the_table_leaves_it_as_it_is() {
    let note = append(r#"[{"cells":["A note"]}]"#);
    let merge = op("merge", "Ledger", r#","range":"A4:C4""#);
    for lines in [[note.as_str(), &merge], [&merge, &note]] {
        assert_eq!(ranges_after(&sheet(3, ""), &["A1:C3"], &lines), ["A1:C3"]);
    }
    // One an `unmerge` removes is no longer there.
    let unmerge = op("unmerge", "Ledger", r#","range":"A4:C4""#);
    let lines = [note.as_str(), &merge, &unmerge];
    assert_eq!(ranges_after(&sheet(3, ""), &["A1:C3"], &lines), ["A1:C4"]);
    // One that a filter was removed from.
    let filtered = sheet(3, r#"<autoFilter ref="C4:F9"/>"#);
    let none = op("autoFilter", "Ledger", r#","range":null"#);
    let lines = [note.as_str(), &none];
    assert_eq!(ranges_after(&filtered, &["A1:C3"], &lines), ["A1:C4"]);
}

#[test]
fn a_value_written_under_the_table_before_the_rows_makes_a_gap() {
    let below = cell("A4", r#","value":1"#);
    let one = rows(1);
    let got = |lines: &[&str]| ranges_after(&sheet(3, ""), &["A1:C3"], lines);
    assert_eq!(got(&[&below, &one]), ["A1:C3"]);
    assert_eq!(got(&[&below]), ["A1:C3"]);
    // `merge` with `clearValues` too, over the rows it ends at.
    assert_eq!(got(&[&clear("E4:F6"), &one]), ["A1:C3"]);
}

#[test]
fn a_table_the_session_added_keeps_the_range_of_its_op_beside_one_that_follows() {
    let added = add(
        "Ledger",
        r#""at":"E1","name":"New","columns":["x"],"lastRow":3"#,
    );
    let rows = append(r#"[{"cells":[1,2,3,4,5]}]"#);
    let before = table(1, "A1:C3", "");
    let input = workbook_of(&sheet(3, ""), std::slice::from_ref(&before), &[]);
    let bytes = after(&[&added, &rows], &input);
    assert_eq!(entry(&bytes, FIRST), grown(&before, "A1:C3", "A1:C4"));
    let new = entry(&bytes, "xl/tables/table2.xml");
    assert!(new.contains(r#"displayName="New" ref="E1:E3""#), "{new}");
}
