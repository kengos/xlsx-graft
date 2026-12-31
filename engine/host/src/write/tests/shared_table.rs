//! One table part that two worksheets of the workbook target, end to end through
//! the public functions: the rows of the first sheet, in the order of the
//! worksheet parts, change it, and those of the second do not change it again.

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

/// A workbook of `Ledger` and `Notes`, three rows each, whose relationships
/// target the part of [`shared`], those of `Notes` in another letter case.
fn workbook() -> Vec<u8> {
    let input = workbook_of(&sheet(3, ""), &[shared()], &[]);
    let names = zip_names(&input);
    let notes = sheet(3, "");
    let target = rel_of("rId1", &format!("{R}/table"), "../Tables/TABLE1.xml");
    let notes_rels = rels(&target);
    let parts: Vec<(&str, String)> = (names.iter())
        .map(|name| match name.as_str() {
            "xl/worksheets/sheet2.xml" => (name.as_str(), notes.clone()),
            name => (name, zip_entry(&input, name).unwrap()),
        })
        .collect();
    let mut entries: Vec<(&str, &str)> = (parts.iter())
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    entries.push(("xl/worksheets/_rels/sheet2.xml.rels", &notes_rels));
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

/// The table part after `lines`.
fn part_after(lines: &[&str]) -> String {
    entry(&after(lines, &workbook()), FIRST)
}

fn over(range: &str) -> String {
    let to = format!(r#"ref="{range}""#);
    shared().replacen(r#"ref="A1:C3""#, &to, 2)
}

#[test]
fn the_rows_appended_to_the_second_sheet_leave_the_range_the_first_gave() {
    for (first, second, range) in [(3, 1, "A1:C6"), (1, 3, "A1:C4")] {
        let ops = [append("Ledger", first), append("Notes", second)];
        assert_eq!(part_after(&[&ops[0], &ops[1]]), over(range));
        // The order of the ops does not matter.
        assert_eq!(part_after(&[&ops[1], &ops[0]]), over(range));
    }
    // The table follows the rows of the only sheet that gives it some.
    let beside = op(
        "appendRows",
        "Ledger",
        r#","rows":[{"cells":[null,null,null,1]}]"#,
    );
    let ops = [beside, append("Notes", 2)];
    assert_eq!(part_after(&[&ops[0], &ops[1]]), over("A1:C5"));
}

#[test]
fn the_rows_replaced_on_the_second_sheet_are_refused_at_their_first_op() {
    let found =
        |lines: [&str; 2]| -> Value { refusal(&[OPEN, lines[0], lines[1], MODIFIED], &workbook()) };
    let at = |line: u64| {
        let place = (line, "");
        refused("table_header", "replaceRows", "A1:C3", place, &json!({}))
    };
    let (ledger, notes) = (replace("Ledger"), replace("Notes"));
    assert_eq!(found([&ledger, &notes]), at(3));
    assert_eq!(found([&notes, &ledger]), at(2));
    assert_eq!(found([&append("Ledger", 1), &notes]), at(3));
}

#[test]
fn the_rows_appended_to_the_second_sheet_leave_the_columns_the_first_put_in_order() {
    let ledger = replace("Ledger");
    let alone = part_after(&[&ledger]);
    assert!(alone.contains(r#"ref="A1:C4""#), "{alone}");
    let ids = [30, 10, 20].map(|id| alone.find(&format!(r#"id="{id}""#)).unwrap());
    assert!(ids.is_sorted(), "{alone}");
    assert_eq!(part_after(&[&ledger, &append("Notes", 5)]), alone);
}
