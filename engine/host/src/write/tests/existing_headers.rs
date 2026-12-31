//! The header rows of a table on a worksheet the workbook had, end to end
//! through the public functions: a `cell` op that writes a value to a cell of
//! them and a `replaceRows` op for a sheet that has a table with a header row
//! are `table_header`, and what is accepted (a `style` alone, the cells
//! outside the header rows, a table with no header row, `appendRows` and
//! `merge` with `clearValues`). Each refusal is compared by its code, its
//! args, and the line and pointer of its location; one test of each kind of
//! refusal also compares the whole diagnostic, its severity and message
//! included. A cell op with a fault of its own on a header cell is that fault.
//! The expected values are literals.

use super::existing_cells::{BOLD, MODIFIED, OPEN, STYLES, found, run, written};
use super::existing_rows::{
    LEDGER, NS, R, append, cell, clear, existing, ledger_result, op, part, refusal, refused,
    replace, sheet_1,
};
use crate::support::{main_rels, rel_of, rels, zip};
use serde_json::{Value, json};

const CACHE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml";

/// The table part `number`, named `Items` (1) or `Items<number>`, whose `ref`
/// is `range`, with `attributes` added to its root.
fn table_part(number: usize, range: &str, attributes: &str) -> String {
    let name = if number == 1 {
        "Items".to_owned()
    } else {
        format!("Items{number}")
    };
    format!(
        r#"<table xmlns="{NS}" id="{number}" name="{name}" displayName="{name}" ref="{range}" {attributes}><tableColumns count="3"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/><tableColumn id="3" name="c"/></tableColumns></table>"#
    )
}

/// The workbook of the sheets `Ledger` (`xl/worksheets/sheet1.xml`, with
/// `body` as its content and one table for each of `tables`, as
/// `(ref, attributes of the table's root)`, in the order of its
/// relationships) and `Notes`, with the styles part of the other tests and the
/// pivot cache definitions `caches` (the relationships of the workbook part
/// target them).
pub(super) fn workbook(body: &str, tables: &[(&str, &str)], caches: &[&str]) -> Vec<u8> {
    let tables: Vec<String> = (tables.iter().zip(1..))
        .map(|((range, attributes), number)| table_part(number, range, attributes))
        .collect();
    workbook_of(&part(body), &tables, caches)
}

/// As [`workbook`], with `ledger` as the whole part of the sheet `Ledger` and
/// each of `tables` as a whole table part.
pub(super) fn workbook_of(ledger: &str, tables: &[String], caches: &[&str]) -> Vec<u8> {
    let kind = |name: &str| format!("{R}/{name}");
    let notes = part(r#"<sheetData><row r="1"><c r="A1"><v>9</v></c></row></sheetData>"#);
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="Ledger" sheetId="1" r:id="rId1"/><sheet name="Notes" sheetId="2" r:id="rId2"/></sheets></workbook>"#
    );
    let mut book_rels = rel_of("rId1", &kind("worksheet"), "worksheets/sheet1.xml");
    book_rels += &rel_of("rId2", &kind("worksheet"), "worksheets/sheet2.xml");
    book_rels += &rel_of("rIdS", &kind("styles"), "styles.xml");
    let mut sheet_rels = String::new();
    let mut tables_xml = Vec::new();
    for (index, table) in tables.iter().enumerate() {
        let number = index + 1;
        let target = format!("../tables/table{number}.xml");
        sheet_rels += &rel_of(&format!("rIdT{number}"), &kind("table"), &target);
        tables_xml.push((format!("xl/tables/table{number}.xml"), table.clone()));
    }
    let mut cache_parts = Vec::new();
    for (index, text) in caches.iter().enumerate() {
        let number = index + 1;
        let target = format!("pivotCache/pivotCacheDefinition{number}.xml");
        book_rels += &rel_of(
            &format!("rIdC{number}"),
            &kind("pivotCacheDefinition"),
            &target,
        );
        cache_parts.push((format!("xl/{target}"), (*text).to_owned()));
    }
    let override_of =
        |name: &str, kind: &str| format!(r#"<Override PartName="/{name}" ContentType="{kind}"/>"#);
    let sheet_kind = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let mut overrides = override_of("xl/workbook.xml", &format!("{sheet_kind}.sheet.main+xml"));
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        overrides += &override_of(name, &format!("{sheet_kind}.worksheet+xml"));
    }
    overrides += &override_of("xl/styles.xml", &format!("{sheet_kind}.styles+xml"));
    for (name, _) in &tables_xml {
        overrides += &override_of(name, &format!("{sheet_kind}.table+xml"));
    }
    for (name, _) in &cache_parts {
        overrides += &override_of(name, CACHE);
    }
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{overrides}</Types>"#
    );
    let (book_rels, sheet_rels, main) = (rels(&book_rels), rels(&sheet_rels), main_rels());
    let mut entries = vec![
        ("[Content_Types].xml", types.as_str()),
        ("_rels/.rels", main.as_str()),
        ("xl/workbook.xml", book.as_str()),
        ("xl/_rels/workbook.xml.rels", book_rels.as_str()),
        ("xl/styles.xml", STYLES),
        ("xl/worksheets/sheet1.xml", ledger),
        ("xl/worksheets/sheet2.xml", notes.as_str()),
    ];
    if !tables.is_empty() {
        entries.push(("xl/worksheets/_rels/sheet1.xml.rels", sheet_rels.as_str()));
    }
    entries.extend(
        tables_xml
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str())),
    );
    entries.extend(
        cache_parts
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str())),
    );
    zip(&entries)
}

/// The workbook of `Ledger` with `LEDGER` as its content and one table `Items`
/// whose `ref` is `A1:C5` and whose root has the attributes `attributes`.
fn book_with(attributes: &str) -> Vec<u8> {
    workbook(LEDGER, &[("A1:C5", attributes)], &[])
}

/// The diagnostic of the `table_header` refusal of the op on line `line` at the
/// pointer `pointer`, for the table whose `ref` is `hint`.
fn header_refused(op: &str, hint: &str, line: u64, pointer: &str) -> Value {
    refused("table_header", op, hint, (line, pointer), &json!({}))
}

/// The result of a session that wrote a workbook that has the three cell
/// formats of its styles part, `added` more, and wrote no rows.
fn plain(added: u32) -> Value {
    ledger_result(3 + added, (Value::Null, Value::Null), Value::Null)
}

#[test]
fn a_value_written_to_a_cell_of_the_header_row_is_refused_whatever_the_tag_and_replaceformat() {
    let input = book_with("");
    let keys = [
        r#","value":5"#,
        r#","string":"x""#,
        r#","value":null"#,
        r#","formula":"1+1""#,
        r#","value":5,"style":"Bold""#,
        r#","value":5,"style":"Bold","replaceFormat":true"#,
        r#","value":null,"style":"Bold","replaceFormat":true"#,
    ];
    for at in ["B1", "A1", "C1"] {
        for keys in keys {
            let ops = [OPEN, BOLD, &cell(at, keys), MODIFIED];
            let expected = header_refused("cell", "A1:C5", 3, "/at");
            assert_eq!(refusal(&ops, &input), expected, "{at} {keys}");
        }
    }
}

#[test]
fn a_style_alone_is_written_to_a_cell_of_the_header_row_with_or_without_replaceformat() {
    let input = book_with("");
    let styled = cell("B1", r#","style":"Bold""#);
    let replaced = cell("A1", r#","style":"Bold","replaceFormat":true"#);
    let ops = [OPEN, BOLD, &styled, &replaced, MODIFIED];
    let (report, bytes) = written(&ops, &input);
    assert_eq!(report, plain(1));
    let row_1 = r#"<row r="1"><c r="A1" s="3"><v>1</v></c><c r="B1" s="3"/></row>"#;
    let sheet = sheet_1(&bytes);
    assert!(sheet.contains(row_1), "{sheet}");
}

#[test]
fn the_cells_around_the_header_rows_of_the_table_are_written() {
    // The table is `B2:D6`: its header row is row 2, columns B to D.
    let input = workbook(LEDGER, &[("B2:D6", "")], &[]);
    for at in ["A2", "E2", "B1", "D1", "B3", "D6", "C3", "E7"] {
        let ops = [OPEN, &cell(at, r#","value":5"#), MODIFIED];
        let (report, _) = written(&ops, &input);
        assert_eq!(report, plain(0), "{at}");
    }
    for at in ["B2", "C2", "D2"] {
        let ops = [OPEN, &cell(at, r#","value":5"#), MODIFIED];
        let expected = header_refused("cell", "B2:D6", 2, "/at");
        assert_eq!(refusal(&ops, &input), expected, "{at}");
    }
}

/// The refusal of the `cell` op that writes the number 5 to `at` of the sheet
/// whose table has the attributes `attributes` on its root, or `None` when
/// the session writes the workbook.
fn refusal_of_five(attributes: &str, at: &str) -> Option<Value> {
    let ops = [OPEN, &cell(at, r#","value":5"#), MODIFIED];
    let input = book_with(attributes);
    (run(&ops, &input).0["ok"] != true).then(|| refusal(&ops, &input))
}

#[test]
fn a_headerrowcount_of_0_has_no_header_row_and_one_that_is_not_a_number_has_one_header_row() {
    let header = Some(header_refused("cell", "A1:C5", 2, "/at"));
    for at in ["A1", "C1"] {
        assert_eq!(refusal_of_five(r#"headerRowCount="0""#, at), None, "{at}");
    }
    for count in ["x", "-1", "1.5", ""] {
        let attributes = format!(r#"headerRowCount="{count}""#);
        assert_eq!(refusal_of_five(&attributes, "B1"), header, "{count:?}");
        assert_eq!(refusal_of_five(&attributes, "B2"), None, "{count:?}");
    }
}

#[test]
fn a_headerrowcount_of_2_or_more_gives_that_many_rows_and_no_more_than_the_rows_of_the_ref() {
    let header = Some(header_refused("cell", "A1:C5", 2, "/at"));
    let rows = |count: &str| -> Vec<Option<Value>> {
        let attributes = format!(r#"headerRowCount="{count}""#);
        let ats = ["B1", "B2", "B3", "B4", "B5", "B6"];
        ats.iter()
            .map(|at| refusal_of_five(&attributes, at))
            .collect()
    };
    // The rows 1 to 6 of the column B; the table is `A1:C5`.
    let free = || None;
    assert_eq!(
        rows("1"),
        [header.clone(), free(), free(), free(), free(), free()]
    );
    assert_eq!(
        rows("2"),
        [
            header.clone(),
            header.clone(),
            free(),
            free(),
            free(),
            free()
        ]
    );
    let all_five = [
        header.clone(),
        header.clone(),
        header.clone(),
        header.clone(),
        header.clone(),
        free(),
    ];
    assert_eq!(rows("5"), all_five);
    // More rows than the `ref` has: the rows of the `ref` and no more.
    assert_eq!(rows("9"), all_five);
    assert_eq!(refusal_of_five(r#"headerRowCount="2""#, "C2"), header);
}

#[test]
fn the_whole_diagnostic_of_a_cell_and_of_a_replacerows_refused_as_table_header() {
    let input = book_with("");
    let ops = [OPEN, &cell("B1", r#","value":5"#), MODIFIED];
    let report = found(&ops, &input);
    assert_eq!(
        report["diagnostics"][0],
        json!({
            "code": "op_refused",
            "severity": "error",
            "message": "the op would write to the header rows of the table `A1:C5`, and Excel repairs a table whose header cell is not the name of its column",
            "decidedBy": null,
            "fix": null,
            "args": {"reason": "table_header", "op": "cell", "hint": "A1:C5"},
            "location": {"line": 2, "pointer": "/at"},
        })
    );
    assert_eq!(
        report["counts"],
        json!({"error": 1, "warn": 0, "notice": 0})
    );
    let rows = replace(r#"[{"cells":[1]}]"#);
    let report = found(&[OPEN, &rows, MODIFIED], &input);
    assert_eq!(
        report["diagnostics"][0],
        json!({
            "code": "op_refused",
            "severity": "error",
            "message": "`replaceRows` cannot keep the table `A1:C5`: it takes rows only for the one table of a sheet, with one header row, no totals row and the cells of the sheet as its data, and the row of its header must hold the name of each of its columns once; the reference page `write-ops-tables` gives every condition",
            "decidedBy": null,
            "fix": null,
            "args": {"reason": "table_header", "op": "replaceRows", "hint": "A1:C5"},
            "location": {"line": 2, "pointer": ""},
        })
    );
}

/// The diagnostic of the `op_invalid` fault `reason` of the `cell` op on line
/// 2 at `pointer`.
fn invalid(reason: &str, hint: &str, pointer: &str) -> Value {
    json!({
        "code": "op_invalid",
        "args": {"reason": reason, "op": "cell", "hint": hint},
        "location": {"line": 2, "pointer": pointer},
    })
}

#[test]
fn a_cell_op_with_a_fault_of_its_own_on_a_header_cell_is_that_fault_and_not_table_header() {
    let input = book_with("");
    let refusal_of = |keys: &str| refusal(&[OPEN, &cell("B1", keys), MODIFIED], &input);
    // A key a cell does not have; the op writes no value.
    let unknown = refusal_of(r#","bogus":1"#);
    assert_eq!(unknown, invalid("unknown_key", "", "/bogus"));
    // A style no op declared.
    let undeclared = refusal_of(r#","value":5,"style":"Nope""#);
    assert_eq!(undeclared, invalid("style_undeclared", "", "/style"));
    let undeclared = refusal_of(r#","value":5,"style":"Nope","replaceFormat":true"#);
    assert_eq!(undeclared, invalid("style_undeclared", "", "/style"));
    // `replaceFormat` with no style.
    let required = refusal_of(r#","value":5,"replaceFormat":true"#);
    assert_eq!(required, invalid("required", "style", ""));
}

#[test]
fn replacerows_for_a_sheet_that_has_a_table_with_a_header_row_is_refused_with_the_first_ref() {
    let rows = replace(r#"[{"cells":[1]}]"#);
    let expected = header_refused("replaceRows", "A1:C5", 2, "");
    assert_eq!(refusal(&[OPEN, &rows, MODIFIED], &book_with("")), expected);
    // The first table with a header row in the order of the relationships:
    // the table `J1:K3` with `headerRowCount="0"`, earlier in the relationships,
    // is not the hint.
    let tables = [
        ("J1:K3", r#"headerRowCount="0""#),
        ("D1:E4", ""),
        ("A1:C5", ""),
    ];
    let input = workbook(LEDGER, &tables, &[]);
    let expected = header_refused("replaceRows", "D1:E4", 2, "");
    assert_eq!(refusal(&[OPEN, &rows, MODIFIED], &input), expected);
    // A `replaceRows` with no row is refused too: it removes every row of the
    // sheet, the header row of the table included.
    let none = replace("[]");
    let expected = header_refused("replaceRows", "A1:C5", 2, "");
    assert_eq!(refusal(&[OPEN, &none, MODIFIED], &book_with("")), expected);
}

#[test]
fn replacerows_for_a_sheet_whose_tables_have_no_header_row_or_for_a_sheet_with_no_table_is_written()
{
    let rows = r#"[{"cells":[1]}]"#;
    let first_row = (json!(1), json!(1));
    let replaced = ledger_result(3, first_row, json!("replaceRows"));
    let input = book_with(r#"headerRowCount="0""#);
    let (report, bytes) = written(&[OPEN, &replace(rows), MODIFIED], &input);
    assert_eq!(report, replaced);
    assert_eq!(
        sheet_1(&bytes),
        part(
            r#"<dimension ref="A1"/><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>"#
        )
    );
    // The tables of the sheet `Ledger` are not checked for a `replaceRows` of
    // the sheet `Notes`.
    let notes = op("replaceRows", "Notes", &format!(r#","rows":{rows}"#));
    let (report, _) = written(&[OPEN, &notes, MODIFIED], &book_with(""));
    let sheets = json!([
        existing("Ledger", (Value::Null, Value::Null), Value::Null),
        existing("Notes", (json!(1), json!(1)), json!("replaceRows")),
    ]);
    assert_eq!(report["sheets"], sheets);
    assert_eq!(report["ok"], true);
}

#[test]
fn a_cell_in_the_appended_rows_is_row_in_appended_rows_before_it_is_table_header() {
    // The last row of the part is 3, so the first row `appendRows` writes is
    // 4, the header row of the table `A4:C6`.
    let input = workbook(LEDGER, &[("A4:C6", "")], &[]);
    let rows = append(r#"[{"cells":[1]}]"#);
    let ops = [OPEN, &rows, &cell("B4", r#","value":5"#), MODIFIED];
    let extra = json!({"row": 4, "firstRow": 4});
    let expected = refused("row_in_appended_rows", "cell", "", (3, "/at"), &extra);
    assert_eq!(refusal(&ops, &input), expected);
    // `appendRows` does not compare its rows with the header rows of the
    // tables: row 4 is appended although it is the header row of the table
    // `A4:C6`.
    let (report, bytes) = written(&[OPEN, &rows, MODIFIED], &input);
    let rows_written = (json!(4), json!(4));
    assert_eq!(report, ledger_result(3, rows_written, json!("appendRows")));
    assert!(sheet_1(&bytes).contains(r#"<row r="4"><c r="A4"><v>1</v></c></row>"#));
}

#[test]
fn replacerows_after_a_cell_is_rows_edited_before_it_is_table_header() {
    let ops = [
        OPEN,
        &cell("B3", r#","value":5"#),
        &replace(r#"[{"cells":[1]}]"#),
        MODIFIED,
    ];
    let expected = refused("rows_edited", "replaceRows", "", (3, ""), &json!({}));
    assert_eq!(refusal(&ops, &book_with("")), expected);
}

#[test]
fn appendrows_and_a_merge_that_clears_values_are_not_checked_against_the_header_rows() {
    let input = book_with("");
    let rows = append(r#"[{"cells":[1,2,3]}]"#);
    let (report, _) = written(&[OPEN, &rows, MODIFIED], &input);
    let rows_written = (json!(4), json!(4));
    assert_eq!(report, ledger_result(3, rows_written, json!("appendRows")));
    // A range of `clearValues` that overlaps the table is the refusal of
    // `merge`, `merge_table`, found when the op is applied, and a range that
    // does not overlap it is merged.
    let expected = refused("merge_table", "merge", "A1:C5", (2, "/range"), &json!({}));
    assert_eq!(
        refusal(&[OPEN, &clear("B1:C2"), MODIFIED], &input),
        expected
    );
    let (report, _) = written(&[OPEN, &clear("E1:F2"), MODIFIED], &input);
    assert_eq!(report, plain(0));
}
