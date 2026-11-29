//! `pivot-refresh.xlsx` over small workbooks named `pivot.xlsx`: what is
//! written on the sheet `Data` and in the pivot cache definition, the cells
//! it leaves alone and what the output says for each edit it does not make,
//! and the workbooks it refuses.

use super::super::tests::{NS, RELS, TYPES, cells_edit, part_text, zip};
use super::OUTPUT;
use std::path::PathBuf;

const BOOK: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
const WORKSHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const TABLE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml";
const CACHE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml";

const DATA: &str = "/xl/worksheets/sheet2.xml";
const CACHE_PART: &str = "/xl/pivotCache/pivotCacheDefinition1.xml";

/// The parts of a workbook of the sheets `Pivot` (empty) and `second` with the
/// worksheet text `data`, whose Relationships part targets a table part with
/// the text `table`, and a pivot cache definition whose `worksheetSource` has
/// the attributes `source`.
fn book(second: &str, data: &str, table: &str, source: &str) -> Vec<(String, String)> {
    let overrides: String = [
        ("/xl/workbook.xml", BOOK),
        ("/xl/worksheets/sheet1.xml", WORKSHEET),
        ("/xl/worksheets/sheet2.xml", WORKSHEET),
        ("/xl/tables/table1.xml", TABLE),
        (CACHE_PART, CACHE),
    ]
    .iter()
    .map(|(name, kind)| format!(r#"<Override PartName="{name}" ContentType="{kind}"/>"#))
    .collect();
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{overrides}</Types>"#
    );
    let relationships =
        |body: String| format!(r#"<Relationships xmlns="{RELS}">{body}</Relationships>"#);
    let rel = |id: u32, kind: &str, target: &str| {
        format!(r#"<Relationship Id="rId{id}" Type="{TYPES}/{kind}" Target="{target}"/>"#)
    };
    let workbook = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="{TYPES}"><sheets><sheet name="Pivot" sheetId="1" r:id="rId1"/><sheet name="{second}" sheetId="2" r:id="rId2"/></sheets><pivotCaches><pivotCache cacheId="1" r:id="rId3"/></pivotCaches></workbook>"#
    );
    let cache = format!(
        r#"<pivotCacheDefinition xmlns="{NS}" xmlns:r="{TYPES}" invalid="1"><cacheSource type="worksheet"><worksheetSource {source}/></cacheSource></pivotCacheDefinition>"#
    );
    let files = [
        ("[Content_Types].xml", types),
        (
            "_rels/.rels",
            relationships(rel(1, "officeDocument", "xl/workbook.xml")),
        ),
        ("xl/workbook.xml", workbook),
        (
            "xl/_rels/workbook.xml.rels",
            relationships(
                [
                    rel(1, "worksheet", "worksheets/sheet1.xml"),
                    rel(2, "worksheet", "worksheets/sheet2.xml"),
                    rel(
                        3,
                        "pivotCacheDefinition",
                        "pivotCache/pivotCacheDefinition1.xml",
                    ),
                ]
                .concat(),
            ),
        ),
        (
            "xl/worksheets/sheet1.xml",
            format!(r#"<worksheet xmlns="{NS}"><sheetData/></worksheet>"#),
        ),
        ("xl/worksheets/sheet2.xml", data.to_owned()),
        (
            "xl/worksheets/_rels/sheet2.xml.rels",
            relationships(rel(1, "table", "../tables/table1.xml")),
        ),
        ("xl/tables/table1.xml", table.to_owned()),
        ("xl/pivotCache/pivotCacheDefinition1.xml", cache),
    ];
    files
        .into_iter()
        .map(|(name, text)| (name.to_owned(), text))
        .collect()
}

/// A table part of the name `T1` whose `ref` is `range`, with the attributes
/// `extra` on its root.
fn table(range: &str, extra: &str) -> String {
    format!(r#"<table xmlns="{NS}" id="1" name="T1" displayName="T1" ref="{range}"{extra}/>"#)
}

/// A worksheet of the rows 1 to 5 of the cells A to C, the header row
/// first, with `b3` for the cell B3 and `extra` after the cells of row 5.
fn data(b3: &str, extra: &str) -> String {
    let header = ["Item", "Qty", "Price"]
        .iter()
        .zip('A'..)
        .map(|(name, column)| {
            format!(r#"<c r="{column}1" t="inlineStr"><is><t>{name}</t></is></c>"#)
        });
    let mut rows = format!(r#"<row r="1">{}</row>"#, header.collect::<String>());
    for n in 2..=5 {
        let qty = if n == 3 {
            b3.to_owned()
        } else {
            format!(r#"<c r="B{n}"><v>{n}</v></c>"#)
        };
        rows.push_str(&format!(
            r#"<row r="{n}"><c r="A{n}" t="inlineStr"><is><t>x</t></is></c>{qty}<c r="C{n}"><v>{}</v></c>{}</row>"#,
            n * 10,
            if n == 5 { extra } else { "" }
        ));
    }
    format!(r#"<worksheet xmlns="{NS}"><sheetData>{rows}</sheetData></worksheet>"#)
}

/// The usual `Data` sheet.
fn plain() -> String {
    data(r#"<c r="B3"><v>3</v></c>"#, "")
}

/// What `cells-edit` prints for a folder holding `pivot.xlsx` of `parts`, the
/// folder it wrote to and the path of `pivot-refresh.xlsx` in it.
fn refreshed(parts: &[(String, String)]) -> (String, tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    std::fs::write(from.join("pivot.xlsx"), zip(parts)).unwrap();
    let to = dir.path().join("to");
    let mut out = Vec::new();
    cells_edit(&from, &to, &mut out).unwrap();
    let path = to.join(OUTPUT);
    (String::from_utf8(out).unwrap(), dir, path)
}

/// The lines printed after the path of `pivot-refresh.xlsx`.
fn notes(out: &str, path: &std::path::Path) -> Vec<String> {
    let (_, after) = out.split_once(&format!("{}\n", path.display())).unwrap();
    after.lines().map(str::to_owned).collect()
}

#[test]
fn the_body_of_the_table_and_a_far_cell_are_written_and_the_cache_is_marked() {
    let parts = book("Data", &plain(), &table("A1:C5", ""), r#"name="T1""#);
    let (out, dir, path) = refreshed(&parts);
    assert_eq!(notes(&out, &path), Vec::<String>::new(), "{out}");
    let sheet = part_text(&path, DATA);
    for (cell, number) in [
        ("B2", 200),
        ("B3", 300),
        ("B4", 500),
        ("B5", 100),
        ("AA2000", 2000),
    ] {
        let written = format!(r#"<c r="{cell}"><v>{number}</v></c>"#);
        assert!(sheet.contains(&written), "{written}: {sheet}");
    }
    // The header row and the other columns are as they were.
    assert!(
        sheet.contains(r#"<c r="B1" t="inlineStr"><is><t>Qty</t></is></c>"#),
        "{sheet}"
    );
    assert!(sheet.contains(r#"<c r="C2"><v>20</v></c>"#), "{sheet}");
    let cache = part_text(&path, CACHE_PART);
    assert!(
        cache.contains(r#"invalid="1" refreshOnLoad="1">"#),
        "{cache}"
    );
    // The first sheet is not edited here, and `pivot.xlsx` is written as for
    // every workbook.
    let pivot = part_text(&path, "/xl/worksheets/sheet1.xml");
    assert_eq!(
        pivot,
        format!(r#"<worksheet xmlns="{NS}"><sheetData/></worksheet>"#)
    );
    assert!(dir.path().join("to").join("pivot.xlsx").is_file());
    assert!(out.starts_with(&format!(
        "{}\n",
        dir.path().join("to").join("pivot.xlsx").display()
    )));
}

#[test]
fn a_table_that_says_it_has_no_totals_row_is_written_over() {
    for extra in [
        r#" totalsRowCount="0""#,
        r#" totalsRowCount="x""#,
        r#" totalsRowShown="1""#,
    ] {
        let parts = book("Data", &plain(), &table("A1:C5", extra), r#"name="T1""#);
        let (out, _dir, path) = refreshed(&parts);
        assert_eq!(notes(&out, &path), Vec::<String>::new(), "{extra}: {out}");
        assert!(
            part_text(&path, DATA).contains(r#"<c r="B2"><v>200</v></c>"#),
            "{extra}"
        );
    }
}

#[test]
fn no_number_is_written_over_a_table_with_a_totals_row_or_one_that_does_not_hold_the_body() {
    let tables = [
        table("A1:C5", r#" totalsRowCount="1""#),
        table("A1:C3", ""),
        table("B2:C5", ""),
        table("C1:D5", ""),
        table("A1:A5", ""),
    ];
    for table in tables {
        let parts = book("Data", &plain(), &table, r#"name="T1""#);
        let (out, _dir, path) = refreshed(&parts);
        let lines = notes(&out, &path);
        assert_eq!(lines.len(), 1, "{table}: {out}");
        assert!(
            lines[0].starts_with("  wrote no number over B2:B5 of Data: "),
            "{table}: {out}"
        );
        let sheet = part_text(&path, DATA);
        assert!(
            sheet.contains(r#"<c r="B2"><v>2</v></c>"#),
            "{table}: {sheet}"
        );
        assert!(
            sheet.contains(r#"<c r="B5"><v>5</v></c>"#),
            "{table}: {sheet}"
        );
        // The cell outside the table and the pivot cache are still written.
        assert!(
            sheet.contains(r#"<c r="AA2000"><v>2000</v></c>"#),
            "{table}: {sheet}"
        );
        assert!(
            part_text(&path, CACHE_PART).contains(r#"refreshOnLoad="1""#),
            "{table}"
        );
    }
}

#[test]
fn no_number_is_written_over_a_formula_or_the_range_of_an_array_formula() {
    let formula = data(r#"<c r="B3"><f>B2+1</f><v>3</v></c>"#, "");
    let array = data(
        r#"<c r="B3"><v>3</v></c>"#,
        r#"<c r="D5"><f t="array" ref="B4:D5">1</f><v>1</v></c>"#,
    );
    for sheet in [formula, array] {
        let parts = book("Data", &sheet, &table("A1:C5", ""), r#"name="T1""#);
        let (out, _dir, path) = refreshed(&parts);
        let lines = notes(&out, &path);
        assert_eq!(lines.len(), 1, "{out}");
        assert!(
            lines[0].starts_with("  wrote no number over B2:B5 of Data: "),
            "{out}"
        );
        assert!(part_text(&path, DATA).contains(r#"<c r="B2"><v>2</v></c>"#));
    }
}

#[test]
fn a_cache_that_is_not_based_on_the_sheet_is_not_marked_and_the_output_says_so() {
    for source in [
        r#"sheet="Pivot""#,
        r#"name="Missing""#,
        r#"r:id="rId1" name="T1""#,
    ] {
        let parts = book("Data", &plain(), &table("A1:C5", ""), source);
        let (out, _dir, path) = refreshed(&parts);
        let lines = notes(&out, &path);
        assert_eq!(lines.len(), 1, "{source}: {out}");
        assert!(
            lines[0].starts_with("  set no refreshOnLoad: "),
            "{source}: {out}"
        );
        assert!(
            !part_text(&path, CACHE_PART).contains("refreshOnLoad"),
            "{source}"
        );
        assert!(
            part_text(&path, DATA).contains(r#"<c r="B2"><v>200</v></c>"#),
            "{source}"
        );
    }
}

#[test]
fn a_table_part_whose_root_is_not_a_table_writes_no_number_and_does_not_mark_the_cache_whose_source_names_it()
 {
    let other = format!(r#"<other xmlns="{NS}" ref="A1:C5"/>"#);
    let parts = book("Data", &plain(), &other, r#"name="T1""#);
    let (out, _dir, path) = refreshed(&parts);
    let lines = notes(&out, &path);
    assert_eq!(lines.len(), 2, "{out}");
    assert!(
        lines[0].starts_with("  wrote no number over B2:B5 of Data: "),
        "{out}"
    );
    assert!(lines[1].starts_with("  set no refreshOnLoad: "), "{out}");
    assert!(!part_text(&path, CACHE_PART).contains("refreshOnLoad"));
}

#[test]
fn a_workbook_whose_structure_the_pivot_refresh_cannot_read_is_written_without_it() {
    let mut parts = book("Data", &plain(), &table("A1:C5", ""), r#"name="T1""#);
    // The sheet `Pivot` is tied to no part, which the pivot refresh refuses
    // and the sheet `Data` does not depend on.
    let rels = (parts.iter_mut()).find(|(name, _)| name == "xl/_rels/workbook.xml.rels");
    let rels = &mut rels.unwrap().1;
    *rels = rels.replace(
        &format!(
            r#"<Relationship Id="rId1" Type="{TYPES}/worksheet" Target="worksheets/sheet1.xml"/>"#
        ),
        "",
    );
    let (out, _dir, path) = refreshed(&parts);
    let lines = notes(&out, &path);
    assert_eq!(lines.len(), 1, "{out}");
    assert!(lines[0].starts_with("  set no refreshOnLoad: "), "{out}");
    assert!(part_text(&path, DATA).contains(r#"<c r="B2"><v>200</v></c>"#));
    assert!(!part_text(&path, CACHE_PART).contains("refreshOnLoad"));
}

#[test]
fn a_workbook_without_the_sheet_data_is_skipped_and_pivot_xlsx_is_still_written() {
    let parts = book("Other", &plain(), &table("A1:C5", ""), r#"name="T1""#);
    let (out, dir, path) = refreshed(&parts);
    let skipped = out.lines().last().unwrap();
    assert!(skipped.starts_with("skipped "), "{out}");
    assert!(
        skipped.ends_with("pivot.xlsx: the workbook has no worksheet named Data"),
        "{out}"
    );
    assert!(!path.exists());
    assert!(dir.path().join("to").join("pivot.xlsx").is_file());
}

#[test]
fn a_data_sheet_the_engine_cannot_edit_is_skipped() {
    let sheet = format!(r#"<other xmlns="{NS}"/>"#);
    let parts = book("Data", &sheet, &table("A1:C5", ""), r#"name="T1""#);
    let (out, _dir, path) = refreshed(&parts);
    let skipped = out.lines().last().unwrap();
    assert!(skipped.starts_with("skipped "), "{out}");
    assert!(skipped.contains(": the diagnostics are "), "{out}");
    assert!(!path.exists());
}

#[test]
fn a_workbook_that_is_not_named_pivot_has_no_pivot_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    let parts = book("Data", &plain(), &table("A1:C5", ""), r#"name="T1""#);
    std::fs::write(from.join("other.xlsx"), zip(&parts)).unwrap();
    let to = dir.path().join("to");
    cells_edit(&from, &to, &mut Vec::new()).unwrap();
    assert!(to.join("other.xlsx").is_file() && !to.join(OUTPUT).exists());
}

#[test]
fn a_pivot_xlsx_that_is_not_a_zip_is_skipped_for_both_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("from");
    std::fs::create_dir(&from).unwrap();
    std::fs::write(from.join("pivot.xlsx"), b"not a zip").unwrap();
    let to = dir.path().join("to");
    let mut out = Vec::new();
    cells_edit(&from, &to, &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert_eq!(out.lines().count(), 2, "{out}");
    assert!(
        out.lines().all(|line| line.starts_with("skipped ")),
        "{out}"
    );
    assert!(!to.join(OUTPUT).exists());
}
