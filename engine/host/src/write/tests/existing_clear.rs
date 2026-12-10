//! The `merge` op with `clearValues` on a worksheet the workbook had, end to
//! end through the public functions: the cells it clears when its op is
//! applied, the recalculation it asks for, the merged ranges it counts, the
//! last row of its range, which the first row of a later `appendRows`
//! follows, and each refusal (a range that overlaps a merged range or a
//! table, too many merged ranges, a cell a formula owns) as the whole
//! diagnostic with its code, its args, and the line and pointer of its
//! location. The expected values are literals.

use super::existing_cells::{MODIFIED, OPEN, calc_pr, run, written};
use super::existing_rows::{
    FULL_CALC, LEDGER, NS, R, append, book, book_of, cell, clear, existing, ledger_result, op,
    part, refusal, refused, result, sheet_1, untouched,
};
use crate::support::{main_rels, rel_of, rels, zip};
use serde_json::{Value, json};

#[test]
fn a_merge_that_clears_values_clears_them_when_its_op_is_applied_and_a_later_cell_keeps_its_value()
{
    let ops = [
        OPEN,
        &cell("B2", r#","value":1"#),
        &clear("A1:B3"),
        &cell("B3", r#","value":9"#),
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &book());
    assert_eq!(report, untouched());
    assert_eq!(
        sheet_1(&bytes),
        part(concat!(
            r#"<dimension ref="A1:B3"/><sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="2"><c r="B2"/></row>"#,
            r#"<row r="3"><c r="A3"/><c r="B3"><v>9</v></c></row></sheetData>"#,
            r#"<mergeCells count="1"><mergeCell ref="A1:B3"/></mergeCells>"#,
        ))
    );
    assert_eq!(calc_pr(&bytes).as_deref(), Some(FULL_CALC));
}

#[test]
fn the_unmerge_of_the_range_of_a_merge_that_cleared_values_removes_the_merge_and_leaves_the_values_cleared()
 {
    let ops = [
        OPEN,
        &clear("A1:B3"),
        &op("unmerge", "Ledger", r#","range":"A1:B3""#),
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &book());
    assert_eq!(report, untouched());
    assert_eq!(
        sheet_1(&bytes),
        part(concat!(
            r#"<dimension ref="A1:B3"/><sheetData><row r="1"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="3"><c r="A3"/><c r="B3"/></row></sheetData>"#,
        ))
    );
    // After the unmerge, the range is no longer merged, so another merge of it
    // is not an overlap.
    let again = op("merge", "Ledger", r#","range":"A1:B3""#);
    let ops = [
        OPEN,
        &clear("A1:B3"),
        &op("unmerge", "Ledger", r#","range":"A1:B3""#),
        &again,
        MODIFIED,
    ];
    let (_, bytes) = written(&ops, &book());
    assert!(
        sheet_1(&bytes).ends_with(
            r#"<mergeCells count="1"><mergeCell ref="A1:B3"/></mergeCells></worksheet>"#
        )
    );
}

#[test]
fn a_merge_that_clears_values_asks_for_a_calculation_when_it_is_the_only_op_that_changes_the_sheet()
{
    let (_, bytes) = written(&[OPEN, &clear("A1:B3"), MODIFIED], &book());
    assert_eq!(calc_pr(&bytes).as_deref(), Some(FULL_CALC));
    // A merge without `clearValues` does not ask for a calculation.
    let merge = op("merge", "Ledger", r#","range":"A1:B3""#);
    let (_, bytes) = written(&[OPEN, &merge, MODIFIED], &book());
    assert_eq!(calc_pr(&bytes), None);
}

/// The sheet `Ledger` with a merged range `D5:E6` and a table `J10:K12`.
fn book_with_a_table() -> Vec<u8> {
    let sheet = part(
        r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="D5:E6"/></mergeCells>"#,
    );
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{R}"><sheets><sheet name="Ledger" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let kind = |name: &str| format!("{R}/{name}");
    let book_rels = rels(&rel_of("rId1", &kind("worksheet"), "worksheets/sheet1.xml"));
    let sheet_rels = rels(&rel_of("rId1", &kind("table"), "../tables/table1.xml"));
    let table = format!(
        r#"<table xmlns="{NS}" id="1" name="Items" displayName="Items" ref="J10:K12"><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns></table>"#
    );
    let overrides = |name: &str, kind: &str| {
        format!(
            r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.{kind}+xml"/>"#
        )
    };
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{}{}{}</Types>"#,
        overrides("xl/workbook.xml", "sheet.main"),
        overrides("xl/worksheets/sheet1.xml", "worksheet"),
        overrides("xl/tables/table1.xml", "table"),
    );
    zip(&[
        ("[Content_Types].xml", &types),
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", &book),
        ("xl/_rels/workbook.xml.rels", &book_rels),
        ("xl/worksheets/sheet1.xml", &sheet),
        ("xl/worksheets/_rels/sheet1.xml.rels", &sheet_rels),
        ("xl/tables/table1.xml", &table),
    ])
}

#[test]
fn the_range_of_a_merge_that_clears_values_is_checked_when_its_op_is_applied_and_an_overlap_with_an_earlier_merge_without_clear_values_is_refused_at_the_save()
 {
    let input = book_with_a_table();
    let overlap = refused("merge_overlap", "merge", "D5:E6", (3, "/range"), &json!({}));
    let table = refused("merge_table", "merge", "J10:K12", (2, "/range"), &json!({}));
    // The overlap with a range of the part and with the range of an earlier
    // `merge` with `clearValues` is found when the op is applied, so the fault
    // of a later op (a `merge` that names the sheet `Nope`, which the workbook
    // does not have) is not reported first.
    let missing = r#"{"op":"merge","sheet":"Nope","range":"A1:B2"}"#;
    let ok = clear("A1:B2");
    assert_eq!(
        refusal(&[OPEN, &ok, &clear("E6:F7"), missing, MODIFIED], &input),
        overlap
    );
    assert_eq!(
        refusal(&[OPEN, &clear("K12:L13"), missing, MODIFIED], &input),
        table
    );
    let earlier = refused("merge_overlap", "merge", "G1:H2", (3, "/range"), &json!({}));
    let ops = [OPEN, &clear("G1:H2"), &clear("H2:I3"), missing, MODIFIED];
    assert_eq!(refusal(&ops, &input), earlier);
    // An overlap with the range of an earlier `merge` without `clearValues`,
    // which is merged when the session saves, is found when the session saves,
    // at the line of that earlier `merge`.
    let held = op("merge", "Ledger", r#","range":"F1:G2""#);
    let late = refused("merge_overlap", "merge", "G2:H3", (2, "/range"), &json!({}));
    assert_eq!(
        refusal(&[OPEN, &held, &clear("G2:H3"), MODIFIED], &input),
        late
    );
}

#[test]
fn a_merge_that_clears_values_on_a_part_that_holds_the_most_merged_ranges_is_refused_at_its_line() {
    let held: String = (1..=262_144)
        .map(|row| format!(r#"<mergeCell ref="A{row}:B{row}"/>"#))
        .collect();
    let body = format!(r#"<sheetData/><mergeCells count="262144">{held}</mergeCells>"#);
    let extra = json!({"max": 262_144});
    let expected = refused("merges_too_many", "merge", "", (2, "/range"), &extra);
    assert_eq!(
        refusal(&[OPEN, &clear("D1:E1"), MODIFIED], &book_of(&body)),
        expected
    );
}

#[test]
fn the_session_counts_the_ranges_of_the_merges_that_cleared_values_and_an_unmerge_removes_them_from_the_count()
 {
    let merges: Vec<String> = (1..=262_143)
        .map(|row| op("merge", "Notes", &format!(r#","range":"G{row}:H{row}""#)))
        .collect();
    let at = |ops: &[String], last: &[&str]| -> Vec<String> {
        let mut all = vec![String::from(OPEN)];
        all.extend(ops.iter().cloned());
        all.extend(last.iter().map(|line| (*line).to_owned()));
        all
    };
    let (first, second) = (clear("A1:B3"), op("merge", "Notes", r#","range":"J1:K1""#));
    let extra = json!({"max": 262_144});
    let expected = refused("merges_too_many", "merge", "", (262_146, "/range"), &extra);
    let lines = at(&merges, &[&first, &second, MODIFIED]);
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert_eq!(refusal(&lines, &book()), expected);
    let unmerge = op("unmerge", "Ledger", r#","range":"A1:B3""#);
    let lines = at(&merges, &[&first, &unmerge, &second, MODIFIED]);
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert_eq!(run(&lines, &book()).0["ok"], true);
}

/// The sheet `Ledger` with an array formula in E1 whose `ref` is E1:E3: the
/// formula owns E2 and E3, and not E1, the cell that holds its text.
fn book_with_a_formula() -> Vec<u8> {
    let body = LEDGER.replace(
        "<v>1</v></c></row>",
        r#"<v>1</v></c><c r="E1"><f t="array" ref="E1:E3">A1:A3</f><v>1</v></c></row>"#,
    );
    book_of(&body)
}

#[test]
fn a_cell_a_merge_clears_that_a_formula_owns_is_refused_at_the_later_of_the_merge_and_the_cell_op()
{
    let input = book_with_a_formula();
    let by_merge = |line: u64| {
        refused(
            "cell_in_formula",
            "merge",
            "E1:E3",
            (line, "/range"),
            &json!({}),
        )
    };
    let by_cell = |line: u64| {
        refused(
            "cell_in_formula",
            "cell",
            "E1:E3",
            (line, "/at"),
            &json!({}),
        )
    };
    let (merge, value) = (clear("D1:F3"), cell("E2", r#","value":1"#));
    assert_eq!(refusal(&[OPEN, &merge, MODIFIED], &input), by_merge(2));
    assert_eq!(
        refusal(&[OPEN, &value, &merge, MODIFIED], &input),
        by_merge(3)
    );
    assert_eq!(
        refusal(&[OPEN, &merge, &value, MODIFIED], &input),
        by_cell(3)
    );
    // `E1:F3` does not clear its top-left cell E1, but clears E2 and E3, which
    // the formula owns. `D1:E1` clears E1, the top-left cell of the formula,
    // which the formula does not own.
    let own = clear("E1:F3");
    assert_eq!(refusal(&[OPEN, &own, MODIFIED], &input), by_merge(2));
    let top = clear("D1:E1");
    assert_eq!(written(&[OPEN, &top, MODIFIED], &input).0["ok"], true);
}

#[test]
fn the_refusal_is_at_the_line_of_the_later_of_several_merges_that_clear_a_cell_a_formula_owns() {
    let input = book_with_a_formula();
    let unmerge = op("unmerge", "Ledger", r#","range":"D1:F3""#);
    let lines = [OPEN, &clear("D1:F3"), &unmerge, &clear("D1:E3"), MODIFIED];
    let expected = refused(
        "cell_in_formula",
        "merge",
        "E1:E3",
        (4, "/range"),
        &json!({}),
    );
    assert_eq!(refusal(&lines, &input), expected);
}

#[test]
fn deleting_a_sheet_removes_the_ranges_of_its_merges_that_cleared_values_from_the_count_of_the_session()
 {
    let merges: Vec<String> = (1..=262_144)
        .map(|row| op("merge", "Notes", &format!(r#","range":"G{row}:H{row}""#)))
        .collect();
    let delete = r#"{"op":"deleteSheet","sheet":"Ledger"}"#;
    let mut lines = vec![String::from(OPEN), clear("A1:B3"), String::from(delete)];
    lines.extend(merges.iter().cloned());
    lines.push(String::from(MODIFIED));
    let all: Vec<&str> = lines.iter().map(String::as_str).collect();
    let (report, _) = written(&all, &book());
    let notes = json!([existing("Notes", (Value::Null, Value::Null), Value::Null)]);
    assert_eq!(report, result(3, &notes));
    // Without the deletion, the session counts the range of the merge on
    // Ledger, so the last merge op on Notes would make the session hold more
    // than 262,144 ranges, and it is refused.
    lines.remove(2);
    let all: Vec<&str> = lines.iter().map(String::as_str).collect();
    let extra = json!({"max": 262_144});
    let expected = refused("merges_too_many", "merge", "", (262_146, "/range"), &extra);
    assert_eq!(refusal(&all, &book()), expected);
}

#[test]
fn the_first_row_of_appendrows_follows_the_last_row_of_a_merge_that_cleared_values() {
    let ops = [
        OPEN,
        &clear("D14:E15"),
        &append(r#"[{"cells":[1]}]"#),
        MODIFIED,
    ];
    let (report, _) = written(&ops, &book());
    assert_eq!(
        report,
        ledger_result(3, (json!(16), json!(16)), json!("appendRows"))
    );
}
