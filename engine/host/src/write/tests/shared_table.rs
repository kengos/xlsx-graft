//! One table part that two worksheets of the workbook target, end to end through
//! the public functions: the rows of neither change it, whether an op names one
//! of the sheets or both, or the session deletes one.

use super::existing_cells::{MODIFIED, OPEN, entry};
use super::existing_headers::workbook_of;
use super::existing_rows::{R, op, refusal, refused};
use super::following::{FIRST, after, sheet, table};
use crate::support::{rel_of, rels, zip, zip_entry, zip_names};
use serde_json::{Value, json};

/// The table over `A1:C3` that the sheets `Ledger` and `Notes` share.
fn shared() -> String {
    table(1, "A1:C3", "")
}

/// The Relationships part of a worksheet, with the `Target` of a table for each
/// of `targets`.
fn targeting(targets: &[&str]) -> String {
    let kind = format!("{R}/table");
    let each = (targets.iter().enumerate())
        .map(|(index, target)| rel_of(&format!("rId{index}"), &kind, target));
    rels(&each.collect::<String>())
}

/// A workbook of `Ledger` and `Notes`, three rows each. `Ledger` has the tables
/// `tables`, and the relationships of `Notes` target the first of them, in
/// another letter case.
fn workbook(tables: &[String]) -> Vec<u8> {
    let input = workbook_of(&sheet(3, ""), tables, &[]);
    let notes_rels = targeting(&["../Tables/TABLE1.xml"]);
    with_parts(
        &input,
        &[
            ("xl/worksheets/sheet2.xml", &sheet(3, "")),
            ("xl/worksheets/_rels/sheet2.xml.rels", &notes_rels),
        ],
    )
}

/// The package `input` with the parts `parts` in place of those of their names,
/// or besides.
fn with_parts(input: &[u8], parts: &[(&str, &str)]) -> Vec<u8> {
    let given = |name: &str| parts.iter().any(|(given, _)| *given == name);
    let kept: Vec<(String, String)> = (zip_names(input).into_iter())
        .filter(|name| !given(name))
        .map(|name| (name.clone(), zip_entry(input, &name).unwrap()))
        .collect();
    let kept = (kept.iter()).map(|(name, text)| (name.as_str(), text.as_str()));
    let entries: Vec<(&str, &str)> = kept.chain(parts.iter().copied()).collect();
    zip(&entries)
}

/// `appendRows` of `count` rows to `sheet`.
fn append(sheet: &str, count: usize) -> String {
    let rows = vec![r#"{"cells":[1,2,3]}"#; count].join(",");
    op("appendRows", sheet, &format!(r#","rows":[{rows}]"#))
}

/// `replaceRows` of `sheet` with the header `c3`, `c1`, `c2` and three rows.
fn replace(sheet: &str) -> String {
    let rows = r#",{"cells":[1,2,3]}"#.repeat(3);
    let header = r#"{"cells":["c3","c1","c2"]}"#;
    op(
        "replaceRows",
        sheet,
        &format!(r#","rows":[{header}{rows}]"#),
    )
}

/// The `table_header` of the `replaceRows` op of line `line`.
fn header_refused(line: u64) -> Value {
    refused(
        "table_header",
        "replaceRows",
        "A1:C3",
        (line, ""),
        &json!({}),
    )
}

#[test]
fn the_rows_appended_to_one_sheet_or_to_both_leave_the_part_as_it_is() {
    let (ledger, notes) = (append("Ledger", 3), append("Notes", 1));
    // The second has no row of values yet: its `insertRow` stays too.
    for table in [shared(), table(1, "A1:C4", r#" insertRow="1""#)] {
        let input = workbook(std::slice::from_ref(&table));
        for lines in [
            &[&*ledger][..],
            &[&*notes],
            &[&*ledger, &*notes],
            &[&*notes, &*ledger],
        ] {
            assert_eq!(entry(&after(lines, &input), FIRST), table, "{lines:?}");
        }
    }
}

#[test]
fn the_rows_of_either_sheet_are_refused_when_the_op_is_read() {
    let input = workbook(&[shared()]);
    let missing = append("Nope", 1);
    for sheet in ["Ledger", "Notes"] {
        // The fault of a later op does not come first.
        let lines = [OPEN, &replace(sheet), &missing, MODIFIED];
        assert_eq!(refusal(&lines, &input), header_refused(2), "{sheet}");
    }
}

#[test]
fn the_part_stays_as_it_is_when_the_session_deletes_the_other_sheet() {
    let input = workbook(&[shared()]);
    let delete = r#"{"op":"deleteSheet","sheet":"Notes"}"#;
    let ledger = append("Ledger", 2);
    for lines in [[delete, &ledger], [&ledger, delete]] {
        assert_eq!(entry(&after(&lines, &input), FIRST), shared());
    }
    let lines = [OPEN, delete, &replace("Ledger"), MODIFIED];
    assert_eq!(refusal(&lines, &input), header_refused(3));
}

#[test]
fn another_table_of_the_sheet_follows_beside_the_one_that_is_shared() {
    let second = |range: &str| table(2, range, "");
    let input = workbook(&[shared(), second("E1:G3")]);
    let rows = op(
        "appendRows",
        "Ledger",
        r#","rows":[{"cells":[1,2,3,null,5,6,7]}]"#,
    );
    let bytes = after(&[&rows], &input);
    assert_eq!(entry(&bytes, FIRST), shared());
    let covered = second("E1:G3").replacen(r#"ref="E1:G3""#, r#"ref="E1:G4""#, 2);
    assert_eq!(entry(&bytes, "xl/tables/table2.xml"), covered);
}

#[test]
fn a_part_that_one_sheet_targets_twice_is_two_tables_that_overlap() {
    let input = workbook_of(&sheet(3, ""), &[shared()], &[]);
    let twice = targeting(&["../tables/table1.xml", "../Tables/TABLE1.xml"]);
    let input = with_parts(&input, &[("xl/worksheets/_rels/sheet1.xml.rels", &twice)]);
    let bytes = after(&[&append("Ledger", 1)], &input);
    assert_eq!(entry(&bytes, FIRST), shared());
    let lines = [OPEN, &replace("Ledger"), MODIFIED];
    assert_eq!(refusal(&lines, &input), header_refused(2));
}
