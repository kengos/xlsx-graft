//! The tables of a worksheet the workbook had whose range follows the rows of
//! `appendRows`, end to end through the public functions: the whole table part
//! written, for a table that follows and, for each condition, for one that does
//! not. A session that a table does not follow is `ok` with no finding.

use super::existing_headers::workbook_of_tables;
use super::existing_rows::{append, ledger_result, op};
use super::tables::table;
use super::{MODIFIED, written};
use crate::support::{played, zip, zip_entry, zip_names};
use serde_json::json;

const OPEN: &str = r#"{"op":"open"}"#;
const ABC: &[&str] = &["a", "b", "c"];

/// A row of the numbers 1 in the cells `cells`.
fn row(number: u32, cells: &[&str]) -> String {
    let cells: String = (cells.iter())
        .map(|column| format!(r#"<c r="{column}{number}"><v>1</v></c>"#))
        .collect();
    format!(r#"<row r="{number}">{cells}</row>"#)
}

/// The content of a worksheet of the rows 1 to `last`, then `after`.
pub(super) fn rows(last: u32, after: &str) -> String {
    let rows: String = (1..=last).map(|number| row(number, &["A", "B"])).collect();
    format!("<sheetData>{rows}</sheetData>{after}")
}

/// The table `Items` of the columns a, b and c on `range`.
pub(super) fn items(range: &str) -> String {
    table(1, "Items", range, ABC)
}

/// As [`items`], with the attribute `attribute` on the root.
pub(super) fn items_with(range: &str, attribute: &str) -> String {
    items(range).replace(" totalsRowShown", &format!(" {attribute} totalsRowShown"))
}

/// The table parts, in order, that the ops `ops` leave of `tables`, on a sheet
/// `Ledger` with the content `body`.
pub(super) fn after(body: &str, tables: &[String], ops: &[&str]) -> Vec<String> {
    let input = workbook_of_tables(body, tables, &[]);
    let bytes = written(&[&[OPEN], ops, &[MODIFIED]].concat(), Some(&input));
    let part = |number| zip_entry(&bytes, &format!("xl/tables/table{number}.xml")).unwrap();
    (1..=tables.len()).map(part).collect()
}

/// The name of the Relationships part of the sheet `Ledger`.
pub(super) const LEDGER_RELS: &str = "xl/worksheets/_rels/sheet1.xml.rels";

/// The workbook `input` with its parts, as `(name, text)`, changed by `change`.
pub(super) fn repacked(input: &[u8], change: impl FnOnce(&mut Vec<(String, String)>)) -> Vec<u8> {
    let mut entries: Vec<(String, String)> = (zip_names(input).into_iter())
        .map(|name| {
            let text = zip_entry(input, &name).unwrap();
            (name, text)
        })
        .collect();
    change(&mut entries);
    let entries: Vec<(&str, &str)> = (entries.iter())
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    zip(&entries)
}

/// The workbook `input` with `more` more relationships of the sheet `Ledger` to
/// the part of its first table.
pub(super) fn targeted_again(input: &[u8], more: usize) -> Vec<u8> {
    repacked(input, |entries| {
        let rels = entries.iter_mut().find(|(name, _)| name == LEDGER_RELS);
        let text = &mut rels.unwrap().1;
        let count = text.matches("<Relationship ").count();
        let first = text.split_once("<Relationship ").unwrap().1;
        let first = first.split_once("/>").unwrap().0.to_owned();
        let again: String = (1..=more)
            .map(|more| {
                let id = format!("rIdT{}", count + more);
                format!("<Relationship {}/>", first.replace("rIdT1", &id))
            })
            .collect();
        *text = text.replace("</Relationships>", &format!("{again}</Relationships>"));
    })
}

#[test]
fn a_table_ends_at_the_last_row_appended_right_below_it() {
    let input = workbook_of_tables(&rows(3, ""), &[items("A1:C3")], &[]);
    let rows = append(r#"[{"cells":["x",1,2]},{"cells":["y",3]}]"#);
    let ops = [OPEN, &rows, MODIFIED].join("\n") + "\n";
    let (report, bytes) = played(&ops, Some(&input));
    let expected = ledger_result(3, (json!(4), json!(5)), json!("appendRows"));
    assert_eq!(report, expected);
    let part = zip_entry(&bytes.unwrap(), "xl/tables/table1.xml").unwrap();
    assert_eq!(part, items("A1:C5"));
}

#[test]
fn a_table_follows_the_rows_of_two_ops_and_the_name_of_a_sheet_renamed() {
    let sum = |sheet: &str| {
        items("A1:C3").replace(
            r#"name="c"/>"#,
            &format!(r#"name="c"><calculatedColumnFormula>{sheet}!A1</calculatedColumnFormula></tableColumn>"#),
        )
    };
    let ops = [
        &append(r#"[{"cells":[1]}]"#),
        r#"{"op":"renameSheet","sheet":"Notes","name":"Memo"}"#,
        &op("appendRows", "Ledger", r#","rows":[{"row":7,"cells":[1]}]"#),
    ];
    let got = after(&rows(3, ""), &[sum("Notes")], &ops);
    assert_eq!(got, [sum("Memo").replace("A1:C3", "A1:C7")]);
}

#[test]
fn an_empty_table_takes_the_rows_from_the_one_below_its_header_and_loses_its_insert_row() {
    let empty = |range: &str| items_with(range, r#"insertRow="1""#);
    let two = append(r#"[{"cells":[1]},{"cells":[2]},{"cells":[3]}]"#);
    let got = after(&rows(1, ""), &[empty("A1:C2")], &[&two]);
    assert_eq!(got, [items("A1:C4")]);
    // One row is in the range the table has already.
    let one = append(r#"[{"cells":[1]}]"#);
    let got = after(&rows(1, ""), &[empty("A1:C2")], &[&one]);
    assert_eq!(got, [items("A1:C2")]);
    // Rows in the range with no cell in its columns leave it empty.
    let beside = append(r#"[{"cells":[null,null,null,1]}]"#);
    let got = after(&rows(1, ""), &[empty("A1:C2")], &[&beside]);
    assert_eq!(got, [empty("A1:C2")]);
    // A table that cannot follow has a row all the same.
    let merged = r#"{"op":"merge","sheet":"Ledger","range":"B3:C3"}"#;
    let got = after(&rows(1, ""), &[empty("A1:C2")], &[&two, merged]);
    assert_eq!(got, [items("A1:C2")]);
    // The rows are below its range: it stays empty.
    let below = append(r#"[{"row":4,"cells":[1]}]"#);
    let got = after(&rows(1, ""), &[empty("A1:C2")], &[&below]);
    assert_eq!(got, [empty("A1:C2")]);
}

#[test]
fn the_first_row_with_a_cell_is_below_the_header_and_no_lower_than_right_below_the_table() {
    let from = |number: u32| {
        append(&format!(
            r#"[{{"row":{number},"cells":[1]}},{{"row":20,"cells":[1]}}]"#
        ))
    };
    for (number, expected) in [(4, "A1:C20"), (5, "A1:C20"), (6, "A1:C20"), (7, "A1:C5")] {
        let got = after(&rows(3, ""), &[items("A1:C5")], &[&from(number)]);
        assert_eq!(got, [items(expected)], "{number}");
    }
    // The header row is row 4: a row on it is not below it.
    for (number, expected) in [(4, "A4:C6"), (5, "A4:C20")] {
        let got = after(&rows(3, ""), &[items("A4:C6")], &[&from(number)]);
        assert_eq!(got, [items(expected)], "{number}");
    }
    // Two header rows, 4 and 5.
    let two = |range: &str| items_with(range, r#"headerRowCount="2""#);
    for (number, expected) in [(5, "A4:C6"), (6, "A4:C20")] {
        let got = after(&rows(3, ""), &[two("A4:C6")], &[&from(number)]);
        assert_eq!(got, [two(expected)], "{number}");
    }
    // With no header row, the first row of the table will do.
    let none = |range: &str| items_with(range, r#"headerRowCount="0""#);
    for (number, expected) in [(4, "A5:C6"), (5, "A5:C20")] {
        let got = after(&rows(3, ""), &[none("A5:C6")], &[&from(number)]);
        assert_eq!(got, [none(expected)], "{number}");
    }
}

#[test]
fn rows_that_end_in_the_table_leave_its_range() {
    for (last, expected) in [(4, "A1:C5"), (5, "A1:C5"), (6, "A1:C6")] {
        let rows_op = append(&format!(
            r#"[{{"row":4,"cells":[1]}},{{"row":{last},"cells":[1]}}]"#
        ));
        let one = append(r#"[{"row":4,"cells":[1]}]"#);
        let given = if last == 4 { &one } else { &rows_op };
        let got = after(&rows(3, ""), &[items("A1:C5")], &[given]);
        assert_eq!(got, [items(expected)], "{last}");
    }
}

#[test]
fn a_row_counts_with_a_cell_of_a_format_alone_and_not_with_a_height_alone() {
    let bold = r#"{"op":"style","name":"Bold","font":{"bold":true}}"#;
    let styled = append(r#"[{"cells":[1]},{"cells":[{"style":"Bold"}]}]"#);
    let got = after(&rows(3, ""), &[items("A1:C3")], &[bold, &styled]);
    assert_eq!(got, [items("A1:C5")]);
    let tall = append(r#"[{"cells":[1]},{"height":30,"cells":[]}]"#);
    let got = after(&rows(3, ""), &[items("A1:C3")], &[&tall]);
    assert_eq!(got, [items("A1:C4")]);
    // The first row with a cell is one row too low.
    let tall = append(r#"[{"height":30,"cells":[]},{"cells":[1]}]"#);
    let got = after(&rows(3, ""), &[items("A1:C3")], &[&tall]);
    assert_eq!(got, [items("A1:C3")]);
}

#[test]
fn a_table_follows_rows_with_a_cell_in_one_of_its_columns() {
    let two = |left: &str, right: &str| {
        [
            table(1, "Left", left, &["a", "b"]),
            table(2, "Right", right, &["d", "e"]),
        ]
    };
    // The cells are in A and G, on either side of the table on D and E.
    let given = append(r#"[{"cells":[1,null,null,null,null,null,1]}]"#);
    let got = after(&rows(3, ""), &two("A1:B3", "D1:E3"), &[&given]);
    assert_eq!(got, two("A1:B4", "D1:E3"));
    for (cells, expected) in [
        ("null,null,1", two("A1:B3", "D1:E3")),
        ("null,1", two("A1:B4", "D1:E3")),
        ("null,null,null,1", two("A1:B3", "D1:E4")),
        ("null,null,null,null,1", two("A1:B3", "D1:E4")),
        ("null,null,null,null,null,1", two("A1:B3", "D1:E3")),
        ("1,1,1,1,1", two("A1:B4", "D1:E4")),
    ] {
        let given = append(&format!(r#"[{{"cells":[{cells}]}}]"#));
        let got = after(&rows(3, ""), &two("A1:B3", "D1:E3"), &[&given]);
        assert_eq!(got, expected, "{cells}");
    }
}

#[test]
fn a_table_whose_range_is_not_of_its_rows_alone_does_not_follow() {
    let given = append(r#"[{"cells":[1,2,3]}]"#);
    let kept = [
        items_with("A1:C3", r#"totalsRowCount="1""#),
        items_with("A1:C3", r#"tableType="queryTable""#),
        items_with("A1:C3", r#"tableType="xml""#),
        // A part that is not of the form of the schema.
        items("A1:C3").replace("<tableStyleInfo", r#"<autoFilter ref="A1:C3"/><tableStyleInfo"#),
        items("A1:C3").replace(
            r#"<autoFilter ref="A1:C3"/>"#,
            concat!(
                r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
                r#"<mc:Fallback><autoFilter ref="A1:C3"/></mc:Fallback></mc:AlternateContent>"#,
            ),
        ),
    ];
    for kept in kept {
        let input = workbook_of_tables(&rows(3, ""), std::slice::from_ref(&kept), &[]);
        let ops = [OPEN, &given, MODIFIED].join("\n") + "\n";
        let (report, bytes) = played(&ops, Some(&input));
        // What `verify` finds in the workbook as it was does not end the session.
        assert_eq!(report["ok"], true, "{report}");
        let part = zip_entry(&bytes.unwrap(), "xl/tables/table1.xml").unwrap();
        assert_eq!(part, kept);
    }
    let worksheet = |range: &str| items_with(range, r#"tableType="worksheet""#);
    let got = after(&rows(3, ""), &[worksheet("A1:C3")], &[&given]);
    assert_eq!(got, [worksheet("A1:C4")]);
}

#[test]
fn a_table_does_not_follow_over_a_merged_range_or_the_filter_of_the_sheet() {
    let given = append(r#"[{"cells":[1]},{"cells":[1]},{"cells":[1]}]"#);
    let ledger = |name: &str, keys: &str| op(name, "Ledger", keys);
    let merge = |range: &str| ledger("merge", &format!(r#","range":"{range}""#));
    let filter = |range: &str| ledger("autoFilter", &format!(r#","range":"{range}""#));
    // The rows appended are 4 to 6.
    for (range, expected) in [
        ("A6:C6", "A1:C3"),
        ("C4:D4", "A1:C3"),
        ("A7:C7", "A1:C6"),
        ("D4:E6", "A1:C6"),
    ] {
        for (before, later) in [
            (vec![merge(range), given.clone()], "merge"),
            (vec![given.clone(), merge(range)], "merge"),
            (vec![given.clone(), filter(range)], "autoFilter"),
        ] {
            let ops: Vec<&str> = before.iter().map(String::as_str).collect();
            let got = after(&rows(3, ""), &[items("A1:C3")], &ops);
            assert_eq!(got, [items(expected)], "{later} {range}");
        }
        let merged = format!(r#"<mergeCells count="1"><mergeCell ref="{range}"/></mergeCells>"#);
        let got = after(&rows(3, &merged), &[items("A1:C3")], &[&given]);
        assert_eq!(got, [items(expected)], "the part merges {range}");
        let filtered = format!(r#"<autoFilter ref="{range}"/>"#);
        let got = after(&rows(3, &filtered), &[items("A1:C3")], &[&given]);
        assert_eq!(got, [items(expected)], "the part filters {range}");
    }
    // A merged range and a filter that the session removes are not in the way.
    let merged = r#"<mergeCells count="1"><mergeCell ref="A6:C6"/></mergeCells>"#;
    let unmerge = ledger("unmerge", r#","range":"A6:C6""#);
    let got = after(&rows(3, merged), &[items("A1:C3")], &[&given, &unmerge]);
    assert_eq!(got, [items("A1:C6")]);
    let filtered = r#"<autoFilter ref="A6:C6"/>"#;
    let unfilter = ledger("autoFilter", r#","range":null"#);
    let got = after(&rows(3, filtered), &[items("A1:C3")], &[&given, &unfilter]);
    assert_eq!(got, [items("A1:C6")]);
}

#[test]
fn a_table_does_not_follow_over_another_table() {
    // The rows appended are 3 and 4. The table on C5:D6, with no rows yet, has
    // its header below them.
    let given = append(r#"[{"cells":[1,2,3]},{"cells":[1,2,3]}]"#);
    let two = |first: &str, second: &str| {
        [
            table(1, "One", first, &["a", "b"]),
            table(2, "Two", second, &["c", "d"]),
        ]
    };
    let got = after(&rows(2, ""), &two("A1:B2", "B4:C5"), &[&given]);
    assert_eq!(got, two("A1:B2", "B4:C5"));
    let got = after(&rows(2, ""), &two("A1:B2", "B5:C6"), &[&given]);
    assert_eq!(got, two("A1:B4", "B5:C6"));
    // No table of a sheet two of whose tables share a cell follows.
    let input = workbook_of_tables(&rows(2, ""), &two("A1:B2", "B1:C2"), &[]);
    let (_, bytes) = played(&([OPEN, &given, MODIFIED].join("\n") + "\n"), Some(&input));
    let part = zip_entry(&bytes.unwrap(), "xl/tables/table1.xml").unwrap();
    assert_eq!(part, table(1, "One", "A1:B2", &["a", "b"]));
    // A table the session adds, to the rows above the ones appended, ends at
    // the last of them.
    let add = |at: &str| {
        op(
            "addTable",
            "Ledger",
            &format!(r#","name":"New","at":"{at}","columns":["x","y"]"#),
        )
    };
    let got = after(&rows(2, ""), &[items("A1:C2")], &[&add("E1"), &given]);
    assert_eq!(got, [items("A1:C4")]);
}

#[test]
fn a_table_whose_part_three_relationships_target_loses_its_insert_row() {
    let empty = items_with("A1:C2", r#"insertRow="1""#);
    let input = targeted_again(&workbook_of_tables(&rows(1, ""), &[empty], &[]), 2);
    let given = append(r#"[{"cells":[1]}]"#);
    let bytes = written(&[OPEN, &given, MODIFIED], Some(&input));
    let part = zip_entry(&bytes, "xl/tables/table1.xml").unwrap();
    assert_eq!(part, items("A1:C2"));
}

#[test]
fn a_table_follows_beside_one_whose_part_two_relationships_target() {
    let one = table(1, "One", "A1:B2", &["a", "b"]);
    let two = |range: &str| table(2, "Two", range, &["d", "e"]);
    let tables = [one.clone(), two("D1:E2")];
    let input = targeted_again(&workbook_of_tables(&rows(2, ""), &tables, &[]), 1);
    for (cells, expected) in [("null,null,null,1", "D1:E3"), ("1", "D1:E2")] {
        let given = append(&format!(r#"[{{"cells":[{cells}]}}]"#));
        let bytes = written(&[OPEN, &given, MODIFIED], Some(&input));
        let part = |number| zip_entry(&bytes, &format!("xl/tables/table{number}.xml")).unwrap();
        assert_eq!([part(1), part(2)], [one.clone(), two(expected)], "{cells}");
    }
}

#[test]
fn a_table_does_not_follow_rows_with_an_array_formula_over_one_of_its_columns() {
    let two = |left: &str, right: &str| {
        [
            table(1, "Left", left, ABC),
            table(2, "Right", right, &["e", "f"]),
        ]
    };
    let formula = |keys: &str| format!(r#"{{"formula":"A1:A2"{keys}}}"#);
    let spill = r#"{"formula":"SEQUENCE(2)"}"#.to_owned();
    for (cells, expected) in [
        // In E alone: the table on A to C follows.
        (
            format!("1,2,3,null,{}", formula(r#","array":"E4:E5""#)),
            two("A1:C4", "E1:F3"),
        ),
        (
            format!("1,2,3,null,{}", formula(r#","array":"E4""#)),
            two("A1:C4", "E1:F3"),
        ),
        (format!("1,2,3,null,{spill}"), two("A1:C4", "E1:F3")),
        // From D, over D to E.
        (
            format!("1,2,3,{},null,1", formula(r#","array":"D4:E4""#)),
            two("A1:C4", "E1:F3"),
        ),
        // In D alone, beside both tables.
        (
            format!("1,2,3,{},1", formula(r#","array":"D4:D5""#)),
            two("A1:C4", "E1:F4"),
        ),
        // In C alone.
        (
            format!("1,2,{},null,1", formula(r#","array":"C4""#)),
            two("A1:C3", "E1:F4"),
        ),
        // A formula of its cell alone is no array formula.
        (
            r#"1,2,{"formula":"A1+1"},null,1"#.to_owned(),
            two("A1:C4", "E1:F4"),
        ),
    ] {
        let given = append(&format!(r#"[{{"cells":[{cells}]}}]"#));
        let got = after(&rows(3, ""), &two("A1:C3", "E1:F3"), &[&given]);
        assert_eq!(got, expected, "{cells}");
    }
}

#[test]
fn a_table_that_follows_keeps_the_conditions_of_its_filter_and_its_sort() {
    let filtered = |range: &str| {
        items(range).replace(
            &format!(r#"<autoFilter ref="{range}"/>"#),
            &format!(
                r#"<autoFilter ref="{range}"><filterColumn colId="0"><filters><filter val="1"/></filters></filterColumn></autoFilter><sortState ref="A2:C3"><sortCondition ref="A2:A3"/></sortState>"#
            ),
        )
    };
    let got = after(
        &rows(3, ""),
        &[filtered("A1:C3")],
        &[&append(r#"[{"cells":[1]}]"#)],
    );
    assert_eq!(got, [filtered("A1:C4")]);
}

#[test]
fn a_cell_written_right_below_a_table_does_not_move_its_range() {
    let cell = op("cell", "Ledger", r#","at":"A4","value":1"#);
    let got = after(&rows(3, ""), &[items("A1:C3")], &[&cell]);
    assert_eq!(got, [items("A1:C3")]);
    // The rows appended are after the cell, so they are one row too low.
    let got = after(
        &rows(3, ""),
        &[items("A1:C3")],
        &[&cell, &append(r#"[{"cells":[1]}]"#)],
    );
    assert_eq!(got, [items("A1:C3")]);
}
