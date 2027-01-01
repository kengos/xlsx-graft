//! The pivot cache definitions a save sets to refresh when the workbook is
//! opened, end to end through the public functions: a cache is set when its
//! data is on a worksheet the session wrote a value to (a `cell` op with a
//! tag, `merge` with `clearValues`, `appendRows`, `replaceRows`), by the root's
//! `refreshOnLoad="1"` of its part, and left as it was when the session only
//! changed formats, heights, merged ranges, widths, panes, links or protections, or
//! wrote nothing. It also covers a sheet renamed before the op that writes the
//! value, and a sheet deleted after it. The expected values are literals.

use super::existing_cells::{BOLD, MODIFIED, OPEN, entry, written};
use super::existing_headers::workbook;
use super::existing_rows::{LEDGER, append, cell, clear, existing, op, result};
use crate::support::zip_entry;
use serde_json::{Value, json};

const CACHE_1: &str = "xl/pivotCache/pivotCacheDefinition1.xml";
const CACHE_2: &str = "xl/pivotCache/pivotCacheDefinition2.xml";

/// The pivot cache definition whose data is the table `Items`, which is on the
/// sheet `Ledger`.
const OF_ITEMS: &str = concat!(
    r#"<pivotCacheDefinition xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" invalid="1">"#,
    r#"<cacheSource type="worksheet"><worksheetSource name="Items"/></cacheSource>"#,
    r#"<cacheFields count="0"/></pivotCacheDefinition>"#,
);

/// The pivot cache definition whose data is the range `A1:A1` of the sheet
/// `Notes`.
const OF_NOTES: &str = concat!(
    r#"<pivotCacheDefinition xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" invalid="1">"#,
    r#"<cacheSource type="worksheet"><worksheetSource ref="A1:A1" sheet="Notes"/></cacheSource>"#,
    r#"<cacheFields count="0"/></pivotCacheDefinition>"#,
);

/// The sheet `Ledger` with a merged range `D5:E6`.
const MERGED: &str = concat!(
    r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>"#,
    r#"<mergeCells count="1"><mergeCell ref="D5:E6"/></mergeCells>"#,
);

/// The workbook of `Ledger` (`body` as its content, the table `Items` at
/// `A1:C5`), `Notes` and the caches `OF_ITEMS` and `OF_NOTES`.
fn book_of(body: &str) -> Vec<u8> {
    workbook(body, &[("A1:C5", "")], &[OF_ITEMS, OF_NOTES])
}

fn book() -> Vec<u8> {
    book_of(LEDGER)
}

/// Which of the two caches the workbook `bytes` has set to refresh when it is
/// opened: the `refreshOnLoad` of the root of each.
fn refreshed(bytes: &[u8]) -> [bool; 2] {
    [CACHE_1, CACHE_2].map(|name| {
        let text = entry(bytes, name);
        let start = text.find("<pivotCacheDefinition").unwrap();
        let root = &text[start..start + text[start..].find('>').unwrap()];
        root.contains(r#"refreshOnLoad="1""#)
    })
}

/// Which caches the session `ops` sets to refresh, on `input`.
fn set_by(ops: &[&str], input: &[u8]) -> [bool; 2] {
    let (report, bytes) = written(ops, input);
    assert_eq!(report["ok"], true);
    refreshed(&bytes)
}

fn on_notes(name: &str, keys: &str) -> String {
    op(name, "Notes", keys)
}

#[test]
fn a_value_written_to_a_sheet_sets_the_caches_whose_data_is_on_the_sheet() {
    let value = cell("B2", r#","value":5"#);
    // The result has the keys of every write session: a refreshed cache is
    // not in it.
    let (report, bytes) = written(&[OPEN, &value, MODIFIED], &book());
    let sheets = json!([
        existing("Ledger", (Value::Null, Value::Null), Value::Null),
        existing("Notes", (Value::Null, Value::Null), Value::Null),
    ]);
    assert_eq!(report, result(3, &sheets));
    assert_eq!(refreshed(&bytes), [true, false]);
    let notes = on_notes("cell", r#","at":"B2","value":5"#);
    assert_eq!(set_by(&[OPEN, &notes, MODIFIED], &book()), [false, true]);
    let ops = [OPEN, &value, &notes, MODIFIED];
    assert_eq!(set_by(&ops, &book()), [true, true]);
}

#[test]
fn every_kind_of_op_that_writes_a_value_sets_the_cache() {
    let own = |keys: &str| cell("B2", keys);
    let writes = [
        own(r#","value":5"#),
        own(r#","string":"x""#),
        own(r#","value":null"#),
        own(r#","value":5,"style":"Bold","replaceFormat":true"#),
        // A `merge` with `clearValues` outside the table `A1:C5`: the cleared
        // range sets the cache even though it held no value.
        clear("D1:E2"),
        append(r#"[{"cells":[1]}]"#),
        // An `appendRows` op with no row counts as writing a value to the
        // sheet, as it counts when the session asks for the workbook to be
        // calculated.
        append("[]"),
    ];
    for write in &writes {
        let ops = [OPEN, BOLD, write, MODIFIED];
        assert_eq!(set_by(&ops, &book()), [true, false], "{write}");
    }
    // The `replaceRows` ops name `Notes`, because a `replaceRows` for `Ledger` is
    // refused: the table of `Ledger` has a header row.
    for rows in ["[]", r#"[{"cells":[1]}]"#] {
        let replaced = on_notes("replaceRows", &format!(r#","rows":{rows}"#));
        assert_eq!(set_by(&[OPEN, &replaced, MODIFIED], &book()), [false, true]);
    }
}

#[test]
fn a_session_that_only_changes_formats_heights_merged_ranges_widths_panes_links_notes_or_protections_sets_no_cache()
 {
    let ops = [
        cell("B2", r#","style":"Bold""#),
        cell("B3", r#","style":"Bold","replaceFormat":true"#),
        op("rowHeight", "Ledger", r#","row":12,"height":20"#),
        op("rowHeight", "Ledger", r#","row":1,"height":null"#),
        op("merge", "Ledger", r#","range":"G1:H2""#),
        op("unmerge", "Ledger", r#","range":"D5:E6""#),
        op("columnWidth", "Ledger", r#","columns":"B","width":12"#),
        op("freezePanes", "Ledger", r#","rows":1"#),
        op("autoFilter", "Ledger", r#","range":"G1:H9""#),
        op(
            "hyperlink",
            "Ledger",
            r#","range":"B2","target":{"sheet":"Notes"}"#,
        ),
        op("note", "Ledger", r#","at":"B2","text":"a""#),
        op("protectSheet", "Ledger", ""),
        op("unprotectSheet", "Ledger", ""),
    ];
    let input = book_of(MERGED);
    for one in &ops {
        let (report, bytes) = written(&[OPEN, BOLD, one, MODIFIED], &input);
        assert_eq!(report["ok"], true, "{one}");
        assert_eq!(refreshed(&bytes), [false, false], "{one}");
        let before = zip_entry(&input, CACHE_1);
        assert_eq!(zip_entry(&bytes, CACHE_1), before, "{one}");
    }
    // All of them in one session: the session wrote no value to the sheet
    // `Ledger`, so no cache is set.
    let mut lines = vec![OPEN, BOLD];
    lines.extend(ops.iter().map(String::as_str));
    lines.push(MODIFIED);
    assert_eq!(set_by(&lines, &input), [false, false]);
}

#[test]
fn a_session_that_writes_to_no_existing_sheet_leaves_the_caches_as_they_were() {
    let (_, bytes) = written(&[OPEN, MODIFIED], &book());
    assert_eq!(refreshed(&bytes), [false, false]);
    assert_eq!(zip_entry(&bytes, CACHE_1), zip_entry(&book(), CACHE_1));
    assert_eq!(zip_entry(&bytes, CACHE_2), zip_entry(&book(), CACHE_2));
    // The sheet a session added is not one the workbook had: its rows are not
    // the data of a cache.
    let add = r#"{"op":"addSheet","name":"Extra"}"#;
    let rows = r#"{"op":"rows","sheet":"Extra","rows":[{"cells":[1]}]}"#;
    assert_eq!(
        set_by(&[OPEN, add, rows, MODIFIED], &book()),
        [false, false]
    );
}

#[test]
fn a_cache_that_is_already_set_is_left_as_it_was() {
    let set = OF_ITEMS.replace(r#"invalid="1""#, r#"refreshOnLoad="1""#);
    let input = workbook(LEDGER, &[("A1:C5", "")], &[&set, OF_NOTES]);
    let value = cell("B2", r#","value":5"#);
    let (_, bytes) = written(&[OPEN, &value, MODIFIED], &input);
    assert_eq!(entry(&bytes, CACHE_1), set);
}

#[test]
fn a_renamed_sheet_is_still_the_data_of_its_cache_and_the_cache_names_the_new_name() {
    let rename = r#"{"op":"renameSheet","sheet":"Notes","name":"Memo"}"#;
    let value = op("cell", "Memo", r#","at":"B2","value":5"#);
    let (report, bytes) = written(&[OPEN, rename, &value, MODIFIED], &book());
    assert_eq!(report["ok"], true);
    assert_eq!(refreshed(&bytes), [false, true]);
    assert_eq!(
        entry(&bytes, CACHE_2),
        OF_NOTES
            .replace(r#"invalid="1""#, r#"invalid="1" refreshOnLoad="1""#)
            .replace(r#"sheet="Notes""#, r#"sheet="Memo""#)
    );
}

#[test]
fn a_sheet_that_a_later_op_deleted_does_not_set_its_cache() {
    let value = on_notes("cell", r#","at":"B2","value":5"#);
    let delete = r#"{"op":"deleteSheet","sheet":"Notes"}"#;
    let (report, bytes) = written(&[OPEN, &value, delete, MODIFIED], &book());
    assert_eq!(report["ok"], true);
    assert_eq!(refreshed(&bytes), [false, false]);
}
