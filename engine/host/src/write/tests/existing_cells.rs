//! The `cell` op on a worksheet the workbook had, end to end through the
//! public functions: the value it writes, the cell format it keeps, overlays
//! or replaces, the recalculation a value asks for, and what it refuses. Each
//! success is the whole result with the cells and the cell formats written,
//! and each refusal or fault is the whole diagnostic.

use crate::support::{main_rels, played, rel_of, rels, zip, zip_entry};
use serde_json::{Value, json};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(super) const OPEN: &str = r#"{"op":"open"}"#;
pub(super) const MODIFIED: &str =
    r#"{"op":"save","properties":{"modified":"2027-03-04T05:06:07Z"}}"#;
pub(super) const BOLD: &str = r#"{"op":"style","name":"Bold","font":{"bold":true}}"#;
const PERCENT: &str = r#"{"op":"style","name":"Percent","numberFormat":"0%"}"#;
const RED: &str = r##"{"op":"style","name":"Red","font":{"color":"#FF0000"}}"##;

/// The styles part of the workbook: three cell formats, `0` the default, `1`
/// the number format `0.00` and `2` the number format `0%`.
pub(super) const STYLES: &str = concat!(
    r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    r#"<fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts>"#,
    r#"<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>"#,
    r#"<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>"#,
    r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#,
    r#"<cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#,
    r#"<xf numFmtId="2" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
    r#"<xf numFmtId="9" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs>"#,
    r#"</styleSheet>"#,
);

/// The worksheet `Report`: B3 has the cell format 1, D3 the cell format 2 and
/// a value, and A1 is a formula with its cached value.
const REPORT: &str = concat!(
    r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    r#"<sheetData><row r="1"><c r="A1"><f>1+1</f><v>2</v></c></row>"#,
    r#"<row r="3"><c r="B3" s="1"><v>5</v></c><c r="D3" s="2"><v>7</v></c></row></sheetData></worksheet>"#,
);

/// The workbook of the sheet `Report` (`xl/worksheets/sheet1.xml`) with
/// `sheet` as its part.
fn workbook_of(sheet: &str) -> Vec<u8> {
    workbook_styled(sheet, STYLES)
}

/// As [`workbook_of`], with `styles` as the styles part.
fn workbook_styled(sheet: &str, styles: &str) -> Vec<u8> {
    workbook_with(&[("Report", sheet)], Some(styles), ("", false))
}

/// A workbook of the worksheets `sheets` (name and part, in this order, as
/// `xl/worksheets/sheet<n>.xml`), with `styles` as its styles part when it is
/// `Some`, `properties` as the `workbookPr` element and the Strict namespaces
/// when `strict` is set.
pub(super) fn workbook_with(
    sheets: &[(&str, &str)],
    styles: Option<&str>,
    (properties, strict): (&str, bool),
) -> Vec<u8> {
    let (main, relationships) = if strict {
        (
            "http://purl.oclc.org/ooxml/spreadsheetml/main",
            "http://purl.oclc.org/ooxml/officeDocument/relationships",
        )
    } else {
        (NS, R)
    };
    let entries: String = (1..=sheets.len())
        .map(|n| {
            let name = sheets[n - 1].0;
            format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#)
        })
        .collect();
    let book = format!(
        r#"<workbook xmlns="{main}" xmlns:r="{relationships}">{properties}<sheets>{entries}</sheets></workbook>"#
    );
    let kind = |name: &str| format!("{relationships}/{name}");
    let mut related: String = (1..=sheets.len())
        .map(|n| {
            rel_of(
                &format!("rId{n}"),
                &kind("worksheet"),
                &format!("worksheets/sheet{n}.xml"),
            )
        })
        .collect();
    let part = |name: &str, kind: &str| {
        format!(
            r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.{kind}+xml"/>"#
        )
    };
    let mut overrides = part("xl/workbook.xml", "sheet.main");
    for n in 1..=sheets.len() {
        overrides += &part(&format!("xl/worksheets/sheet{n}.xml"), "worksheet");
    }
    if styles.is_some() {
        related += &rel_of("rIdStyles", &kind("styles"), "styles.xml");
        overrides += &part("xl/styles.xml", "styles");
    }
    let book_rels = rels(&related);
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{overrides}</Types>"#
    );
    let names: Vec<String> = (1..=sheets.len())
        .map(|n| format!("xl/worksheets/sheet{n}.xml"))
        .collect();
    let main = main_rels();
    let mut entries = vec![
        ("[Content_Types].xml", types.as_str()),
        ("_rels/.rels", main.as_str()),
        ("xl/workbook.xml", &book),
        ("xl/_rels/workbook.xml.rels", &book_rels),
    ];
    entries.extend(styles.map(|styles| ("xl/styles.xml", styles)));
    for (name, (_, sheet)) in names.iter().zip(sheets) {
        entries.push((name.as_str(), sheet));
    }
    zip(&entries)
}

/// The worksheet `Report` with an array formula in E1 that owns E1:E10.
fn with_array_formula() -> String {
    REPORT.replace(
        "<v>2</v></c></row>",
        r#"<v>2</v></c><c r="E1"><f t="array" ref="E1:E10">A1:A10</f><v>1</v></c></row>"#,
    )
}

fn workbook() -> Vec<u8> {
    workbook_of(REPORT)
}

pub(super) fn run(lines: &[&str], input: &[u8]) -> (Value, Option<Vec<u8>>) {
    played(&(lines.join("\n") + "\n"), Some(input))
}

/// The result and the workbook of a session that is `ok`.
pub(super) fn written(lines: &[&str], input: &[u8]) -> (Value, Vec<u8>) {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], true, "{report}");
    (report, bytes.unwrap())
}

/// The whole report of a session that is not `ok`.
pub(super) fn found(lines: &[&str], input: &[u8]) -> Value {
    let (report, bytes) = run(lines, input);
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(bytes, None);
    // `origin` is the line of the engine's source that made the diagnostic,
    // which changes with the source and is no part of the report's contract.
    let mut report = report;
    for diagnostic in report["diagnostics"].as_array_mut().unwrap() {
        let origin = diagnostic.as_object_mut().unwrap().remove("origin");
        assert!(origin.is_some_and(|origin| origin.is_string()));
    }
    report
}

/// The report of a session stopped by the one diagnostic `diagnostic` (its
/// `decidedBy` and `fix` are `null` and are added here): no workbook is
/// written, so there is no `stylesPart` and no sheet.
fn stopped(mut diagnostic: Value) -> Value {
    diagnostic["decidedBy"] = Value::Null;
    diagnostic["fix"] = Value::Null;
    json!({
        "ok": false,
        "failOn": "error",
        "counts": {"error": 1, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
        "error": null,
        "diagnostics": [diagnostic],
        "carriedDiagnostics": [],
        "stylesPart": null,
        "sheets": [],
    })
}

/// The result of a session that wrote the workbook, with the cell formats
/// the styles part has and the number of those the session added.
fn result(cell_formats: u32, added: u32) -> Value {
    json!({
        "ok": true,
        "failOn": "error",
        "counts": {"error": 0, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
        "error": null,
        "diagnostics": [],
        "carriedDiagnostics": [],
        "stylesPart": {"cellFormats": cell_formats, "cellFormatsAdded": added},
        "sheets": [{"name": "Report", "added": false, "firstRow": null, "lastRow": null, "rowsOp": null}],
    })
}

/// The text of `text` from the first `from` to the end of the first `to`
/// after it.
pub(super) fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let start = text.find(from).unwrap();
    let end = start + text[start..].find(to).unwrap() + to.len();
    &text[start..end]
}

pub(super) fn entry(bytes: &[u8], name: &str) -> String {
    zip_entry(bytes, name).unwrap()
}

/// The row 3 of the worksheet written, and the cell formats of the styles
/// part written.
fn row_3(bytes: &[u8]) -> String {
    let sheet = entry(bytes, "xl/worksheets/sheet1.xml");
    between(&sheet, r#"<row r="3""#, "</row>").to_owned()
}

fn cell_xfs(bytes: &[u8]) -> String {
    let styles = entry(bytes, "xl/styles.xml");
    between(&styles, "<cellXfs", "</cellXfs>").to_owned()
}

fn fonts(bytes: &[u8]) -> String {
    let styles = entry(bytes, "xl/styles.xml");
    between(&styles, "<fonts", "</fonts>").to_owned()
}

pub(super) fn calc_pr(bytes: &[u8]) -> Option<String> {
    let book = entry(bytes, "xl/workbook.xml");
    book.contains("<calcPr")
        .then(|| between(&book, "<calcPr", "/>").to_owned())
}

#[test]
fn six_cell_ops_write_a_value_overlay_two_styles_replace_a_format_empty_a_cell_and_write_a_formula()
{
    let ops = [
        OPEN,
        BOLD,
        RED,
        r#"{"op":"cell","sheet":"Report","at":"B3","value":42}"#,
        r#"{"op":"cell","sheet":"Report","at":"B3","style":"Bold"}"#,
        r#"{"op":"cell","sheet":"Report","at":"B3","style":"Red"}"#,
        r#"{"op":"cell","sheet":"Report","at":"C3","string":"x","style":"Bold","replaceFormat":true}"#,
        r#"{"op":"cell","sheet":"Report","at":"D3","value":null}"#,
        r#"{"op":"cell","sheet":"Report","at":"E3","formula":"SUM(B3:D3)"}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &workbook());
    assert_eq!(report, result(5, 2));
    assert_eq!(
        row_3(&bytes),
        concat!(
            r#"<row r="3"><c r="B3" s="4"><v>42</v></c>"#,
            r#"<c r="C3" s="3" t="inlineStr"><is><t>x</t></is></c>"#,
            r#"<c r="D3" s="2"/>"#,
            r#"<c r="E3"><f>SUM(B3:D3)</f></c></row>"#,
        )
    );
    // C3's format is the first cell format added: the default with Bold. B3's
    // is the one added when the session saves: the part's cell format 1 with
    // Bold and Red, and no cell format for B3 with Bold alone.
    assert_eq!(
        cell_xfs(&bytes),
        concat!(
            r#"<cellXfs count="5"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#,
            r#"<xf numFmtId="2" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
            r#"<xf numFmtId="9" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
            r#"<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>"#,
            r#"<xf numFmtId="2" fontId="2" fillId="0" borderId="0" xfId="0" applyNumberFormat="1" applyFont="1"/></cellXfs>"#,
        )
    );
    assert_eq!(
        fonts(&bytes),
        concat!(
            r#"<fonts count="3"><font><sz val="11"/><name val="Calibri"/></font>"#,
            r#"<font><b/><sz val="11"/><name val="Calibri"/></font>"#,
            r#"<font><b/><sz val="11"/><color rgb="FFFF0000"/><name val="Calibri"/></font></fonts>"#,
        )
    );
    assert_eq!(
        calc_pr(&bytes).as_deref(),
        Some(r#"<calcPr fullCalcOnLoad="1"/>"#)
    );
}

#[test]
fn a_cell_op_of_a_style_alone_changes_the_format_and_does_not_ask_for_a_calculation() {
    let ops = [
        OPEN,
        BOLD,
        r#"{"op":"cell","sheet":"Report","at":"B3","style":"Bold"}"#,
        r#"{"op":"cell","sheet":"Report","at":"F9","style":"Bold"}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &workbook());
    assert_eq!(report, result(5, 2));
    let sheet = entry(&bytes, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><f>1+1</f><v>2</v></c></row>"#,
            r#"<row r="3"><c r="B3" s="3"><v>5</v></c><c r="D3" s="2"><v>7</v></c></row>"#,
            r#"<row r="9"><c r="F9" s="4"/></row></sheetData>"#,
        )
    );
    assert_eq!(calc_pr(&bytes), None);
}

#[test]
fn an_overlay_after_a_replacement_is_laid_over_the_format_the_replacement_gave() {
    let ops = [
        OPEN,
        BOLD,
        PERCENT,
        r#"{"op":"cell","sheet":"Report","at":"B3","string":"x","style":"Bold","replaceFormat":true}"#,
        r#"{"op":"cell","sheet":"Report","at":"B3","style":"Percent"}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &workbook());
    assert_eq!(report, result(5, 2));
    assert_eq!(
        row_3(&bytes),
        concat!(
            r#"<row r="3"><c r="B3" s="4" t="inlineStr"><is><t>x</t></is></c>"#,
            r#"<c r="D3" s="2"><v>7</v></c></row>"#,
        )
    );
    // The cell format 3 is the default with Bold (the replacement), and 4 is
    // that with the percent number format laid over it. Were the percent laid
    // over the part's cell format 1 or the default, the cell format would not
    // have Bold (`fontId="1"`).
    assert_eq!(
        cell_xfs(&bytes),
        concat!(
            r#"<cellXfs count="5"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#,
            r#"<xf numFmtId="2" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
            r#"<xf numFmtId="9" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
            r#"<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>"#,
            r#"<xf numFmtId="9" fontId="1" fillId="0" borderId="0" xfId="0" applyNumberFormat="1" applyFont="1"/></cellXfs>"#,
        )
    );
    assert_eq!(
        fonts(&bytes),
        concat!(
            r#"<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font>"#,
            r#"<font><b/><sz val="11"/><name val="Calibri"/></font></fonts>"#,
        )
    );
}

#[test]
fn a_value_for_a_cell_a_formula_owns_is_refused_at_the_last_line_that_wrote_it() {
    let sheet = with_array_formula();
    let input = workbook_of(&sheet);
    let at = |at: &str, value: u32| {
        format!(r#"{{"op":"cell","sheet":"Report","at":"{at}","value":{value}}}"#)
    };
    let (first, second, third) = (at("E5", 1), at("B3", 2), at("E5", 3));
    let expected = stopped(json!({
        "code": "op_refused",
        "severity": "error",
        "message": "the cell is in the range `E1:E10` of a formula, which owns the value of its cells, so the op cannot write a value to it",
        "args": {"reason": "cell_in_formula", "op": "cell", "hint": "E1:E10"},
        "location": {"line": 4, "pointer": "/at"},
    }));
    let ops = [OPEN, &first, &second, &third, MODIFIED];
    assert_eq!(found(&ops, &input), expected);
}

#[test]
fn a_style_of_a_cell_in_a_formula_is_not_refused() {
    let sheet = with_array_formula();
    let ops = [
        OPEN,
        BOLD,
        r#"{"op":"cell","sheet":"Report","at":"E5","style":"Bold"}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &workbook_of(&sheet));
    assert_eq!(report, result(4, 1));
    let sheet = entry(&bytes, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><f>1+1</f><v>2</v></c>"#,
            r#"<c r="E1"><f t="array" ref="E1:E10">A1:A10</f><v>1</v></c></row>"#,
            r#"<row r="3"><c r="B3" s="1"><v>5</v></c><c r="D3" s="2"><v>7</v></c></row>"#,
            r#"<row r="5"><c r="E5" s="3"/></row></sheetData>"#,
        )
    );
}

#[test]
fn replace_format_without_a_style_is_required_style_at_the_cell() {
    let ops = [
        OPEN,
        r#"{"op":"cell","sheet":"Report","at":"B3","value":1,"replaceFormat":true}"#,
        MODIFIED,
    ];
    let expected = stopped(json!({
        "code": "op_invalid",
        "severity": "error",
        "message": "the op has no `style`",
        "args": {"reason": "required", "op": "cell", "hint": "style"},
        "location": {"line": 2, "pointer": ""},
    }));
    assert_eq!(found(&ops, &workbook()), expected);
}

#[test]
fn replace_format_without_a_style_is_required_before_a_fault_of_the_value_is_looked_for() {
    let ops = [
        OPEN,
        r#"{"op":"cell","sheet":"Report","at":"B3","number":"x","replaceFormat":true}"#,
        MODIFIED,
    ];
    let expected = stopped(json!({
        "code": "op_invalid",
        "severity": "error",
        "message": "the op has no `style`",
        "args": {"reason": "required", "op": "cell", "hint": "style"},
        "location": {"line": 2, "pointer": ""},
    }));
    assert_eq!(found(&ops, &workbook()), expected);
}

#[test]
fn a_style_no_op_declared_is_refused_as_for_a_sheet_the_session_added() {
    for replace in ["", r#","replaceFormat":true"#] {
        let cell = format!(
            r#"{{"op":"cell","sheet":"Report","at":"B3","value":1,"style":"Nope"{replace}}}"#
        );
        let expected = stopped(json!({
            "code": "op_invalid",
            "severity": "error",
            "message": "the op names a style that no earlier `style` op declared",
            "args": {"reason": "style_undeclared", "op": "cell", "hint": ""},
            "location": {"line": 2, "pointer": "/style"},
        }));
        assert_eq!(
            found(&[OPEN, &cell, MODIFIED], &workbook()),
            expected,
            "{replace}"
        );
    }
}

#[test]
fn a_date_that_has_no_serial_date_time_is_date_out_of_range() {
    let cell = r#"{"op":"cell","sheet":"Report","at":"B3","date":"1800-01-01"}"#;
    let expected = stopped(json!({
        "code": "op_refused",
        "severity": "error",
        "message": "the date, time or elapsed time has no serial date-time in the date system of the workbook",
        "args": {"reason": "date_out_of_range", "op": "cell", "hint": ""},
        "location": {"line": 2, "pointer": ""},
    }));
    assert_eq!(found(&[OPEN, cell, MODIFIED], &workbook()), expected);
}

#[test]
fn a_string_past_the_most_a_cell_holds_is_cut_and_reported() {
    let long = "a".repeat(32_768);
    let cell = format!(r#"{{"op":"cell","sheet":"Report","at":"B3","string":"{long}"}}"#);
    let formula = r#"{"op":"cell","sheet":"Report","at":"C3","formula":"1","result":"RESULT"}"#
        .replace("RESULT", &"b".repeat(32_768));
    let (report, bytes) = written(&[OPEN, &cell, &formula, MODIFIED], &workbook());
    let diagnostic = |line: u64, pointer: &str, place: &str| {
        json!({
            "code": "cell_truncated",
            "severity": "warn",
            "message": "the text of a cell of the sheet `Report` is longer than the 32,767 UTF-16 code units a cell holds, so it was cut to that length",
            "decidedBy": null,
            "fix": null,
            "args": {"sheet": "Report"},
            "location": {"line": line, "pointer": pointer, "place": place},
        })
    };
    let mut report = report;
    for diagnostic in report["diagnostics"].as_array_mut().unwrap() {
        diagnostic.as_object_mut().unwrap().remove("origin");
    }
    let mut expected = result(3, 0);
    expected["counts"]["warn"] = json!(2);
    expected["diagnostics"] = json!([diagnostic(2, "", "B3"), diagnostic(3, "/result", "C3")]);
    assert_eq!(report, expected);
    let (a, b) = ("a".repeat(32_767), "b".repeat(32_767));
    assert_eq!(
        row_3(&bytes),
        format!(
            concat!(
                r#"<row r="3"><c r="B3" s="1" t="inlineStr"><is><t>{a}</t></is></c>"#,
                r#"<c r="C3" t="str"><f>1</f><v>{b}</v></c>"#,
                r#"<c r="D3" s="2"><v>7</v></c></row>"#,
            ),
            a = a,
            b = b
        )
    );
}

/// The targets of Excel 2024 and LibreOffice 24.8.
const FOR_LIBREOFFICE: &str =
    r#"{"op":"open","rules":{"targets":["excel >= 2024","libreoffice >= 24.8"]}}"#;

#[test]
fn the_values_but_strings_an_op_wrote_in_the_range_of_an_array_formula_are_removed_when_the_targets_name_another_application()
 {
    let array = r#"{"op":"cell","sheet":"Report","at":"B5","formula":"D3:D5*2","array":"B5:B8","result":14}"#;
    let number = r#"{"op":"cell","sheet":"Report","at":"B6","value":15}"#;
    let string = r#"{"op":"cell","sheet":"Report","at":"B7","value":"x"}"#;
    let error = r##"{"op":"cell","sheet":"Report","at":"B8","error":"#N/A"}"##;
    let ops = [array, number, string, error, MODIFIED];
    let rows = |bytes: &[u8]| {
        let sheet = entry(bytes, "xl/worksheets/sheet1.xml");
        between(&sheet, r#"<row r="5">"#, "</sheetData>").to_owned()
    };
    let (_, bytes) = written(&[&[FOR_LIBREOFFICE], &ops[..]].concat(), &workbook());
    assert_eq!(
        rows(&bytes),
        r#"<row r="5"><c r="B5"><f t="array" ref="B5:B8">D3:D5*2</f></c></row><row r="6"><c r="B6"></c></row><row r="7"><c r="B7" t="inlineStr"><is><t>x</t></is></c></row><row r="8"><c r="B8"></c></row></sheetData>"#
    );
    // Under the targets of Excel alone the values stay.
    let (_, kept) = written(&[&[OPEN], &ops[..]].concat(), &workbook());
    assert_eq!(
        rows(&kept),
        r##"<row r="5"><c r="B5"><f t="array" ref="B5:B8">D3:D5*2</f><v>14</v></c></row><row r="6"><c r="B6"><v>15</v></c></row><row r="7"><c r="B7" t="inlineStr"><is><t>x</t></is></c></row><row r="8"><c r="B8" t="e"><v>#N/A</v></c></row></sheetData>"##
    );
}

#[test]
fn a_value_removes_the_cached_values_of_the_worksheets_when_the_targets_name_another_application() {
    let value = r#"{"op":"cell","sheet":"Report","at":"B3","value":42}"#;
    let (report, bytes) = written(&[FOR_LIBREOFFICE, value, MODIFIED], &workbook());
    assert_eq!(report, result(3, 0));
    let sheet = entry(&bytes, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><f>1+1</f></c></row>"#,
            r#"<row r="3"><c r="B3" s="1"><v>42</v></c><c r="D3" s="2"><v>7</v></c></row></sheetData>"#,
        )
    );
    assert_eq!(
        calc_pr(&bytes).as_deref(),
        Some(r#"<calcPr fullCalcOnLoad="1"/>"#)
    );
    // Under the targets of Excel alone the cached value is kept.
    let (report, kept) = written(&[OPEN, value, MODIFIED], &workbook());
    assert_eq!(report, result(3, 0));
    let sheet = entry(&kept, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><f>1+1</f><v>2</v></c></row>"#,
            r#"<row r="3"><c r="B3" s="1"><v>42</v></c><c r="D3" s="2"><v>7</v></c></row></sheetData>"#,
        )
    );
    // A style alone asks for no calculation under either.
    let style = [
        FOR_LIBREOFFICE,
        BOLD,
        r#"{"op":"cell","sheet":"Report","at":"B3","style":"Bold"}"#,
        MODIFIED,
    ];
    let (report, styled) = written(&style, &workbook());
    assert_eq!(report, result(4, 1));
    let sheet = entry(&styled, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><f>1+1</f><v>2</v></c></row>"#,
            r#"<row r="3"><c r="B3" s="3"><v>5</v></c><c r="D3" s="2"><v>7</v></c></row></sheetData>"#,
        )
    );
    assert_eq!(calc_pr(&styled), None);
}

#[test]
fn a_replacement_with_no_value_gives_the_cell_the_format_of_the_style_and_keeps_its_value() {
    let ops = [
        OPEN,
        BOLD,
        r#"{"op":"cell","sheet":"Report","at":"B3","style":"Bold","replaceFormat":true}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &workbook());
    assert_eq!(report, result(4, 1));
    assert_eq!(
        row_3(&bytes),
        concat!(
            r#"<row r="3"><c r="B3" s="3"><v>5</v></c>"#,
            r#"<c r="D3" s="2"><v>7</v></c></row>"#,
        )
    );
    assert_eq!(calc_pr(&bytes), None);
}

#[test]
fn a_formula_that_spills_is_written_with_its_style_laid_over_the_cell_format() {
    let ops = [
        OPEN,
        BOLD,
        r#"{"op":"cell","sheet":"Report","at":"B3","formula":"SEQUENCE(1,3)","style":"Bold"}"#,
        MODIFIED,
    ];
    let (report, bytes) = written(&ops, &workbook());
    assert_eq!(report, result(4, 1));
    assert_eq!(
        row_3(&bytes),
        concat!(
            r#"<row r="3"><c r="B3" s="3" cm="1"><f t="array" ref="B3">_xlfn.SEQUENCE(1,3)</f></c>"#,
            r#"<c r="D3" s="2"><v>7</v></c></row>"#,
        )
    );
    let metadata = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
        r#"<metadata xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" "#,
        r#"xmlns:xda="http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray">"#,
        r#"<metadataTypes count="1"><metadataType name="XLDAPR" minSupportedVersion="120000" "#,
        r#"copy="1" pasteAll="1" pasteValues="1" merge="1" splitFirst="1" rowColShift="1" "#,
        r#"clearFormats="1" clearComments="1" assign="1" coerce="1" cellMeta="1"/></metadataTypes>"#,
        r#"<futureMetadata name="XLDAPR" count="1"><bk><extLst>"#,
        r#"<ext uri="{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}">"#,
        r#"<xda:dynamicArrayProperties fDynamic="1" fCollapsed="0"/></ext></extLst></bk></futureMetadata>"#,
        r#"<cellMetadata count="1"><bk><rc t="1" v="0"/></bk></cellMetadata></metadata>"#,
    );
    assert_eq!(entry(&bytes, "xl/metadata.xml"), metadata);
}

#[test]
fn an_overlay_the_styles_part_cannot_take_is_refused_at_the_style_of_the_last_op_on_the_first_cell()
{
    let formats = r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#;
    let styles = STYLES.replace(
        &STYLES[STYLES.find("<cellXfs").unwrap()..STYLES.find("</cellXfs>").unwrap()],
        &format!(r#"<cellXfs count="65490">{}"#, formats.repeat(65_490)),
    );
    let input = workbook_styled(REPORT, &styles);
    let cell = |at: &str| format!(r#"{{"op":"cell","sheet":"Report","at":"{at}","style":"Bold"}}"#);
    let (later_cell, first_cell, first_cell_again) = (cell("C5"), cell("B3"), cell("B3"));
    let ops = [
        OPEN,
        BOLD,
        &later_cell,
        &first_cell,
        &first_cell_again,
        MODIFIED,
    ];
    let expected = stopped(json!({
        "code": "op_refused",
        "severity": "error",
        "message": "the styles part would hold more than 65490 cellFormats",
        "args": {"reason": "style_items_too_many", "op": "cell", "hint": "cellFormats", "max": 65_490},
        "location": {"line": 5, "pointer": "/style"},
    }));
    assert_eq!(found(&ops, &input), expected);
}

#[test]
fn a_cell_format_of_the_part_that_the_styles_part_lacks_is_a_failure_of_the_engine() {
    let sheet = REPORT.replace(r#"<c r="B3" s="1">"#, r#"<c r="B3" s="9">"#);
    let ops = [
        OPEN,
        BOLD,
        r#"{"op":"cell","sheet":"Report","at":"B3","style":"Bold"}"#,
        MODIFIED,
    ];
    let (report, bytes) = run(&ops, &workbook_of(&sheet));
    let expected = json!({
        "ok": false,
        "failOn": "error",
        "counts": {"error": 0, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
        "error": {"code": "io", "message": "the styles part has no cell format 9", "detail": null},
        "diagnostics": [],
        "carriedDiagnostics": [],
        "stylesPart": null,
        "sheets": [],
    });
    assert_eq!((report, bytes), (expected, None));
}

#[test]
fn a_style_alone_or_a_replacement_with_no_value_does_not_move_the_line_of_the_last_value_op() {
    let sheet = with_array_formula();
    let cell = |rest: &str| format!(r#"{{"op":"cell","sheet":"Report","at":"E5"{rest}}}"#);
    let (value, style, replace) = (
        cell(r#","value":1"#),
        cell(r#","style":"Bold""#),
        cell(r#","style":"Bold","replaceFormat":true"#),
    );
    let ops = [OPEN, BOLD, &value, &style, &replace, MODIFIED];
    let expected = stopped(json!({
        "code": "op_refused",
        "severity": "error",
        "message": "the cell is in the range `E1:E10` of a formula, which owns the value of its cells, so the op cannot write a value to it",
        "args": {"reason": "cell_in_formula", "op": "cell", "hint": "E1:E10"},
        "location": {"line": 3, "pointer": "/at"},
    }));
    assert_eq!(found(&ops, &workbook_of(&sheet)), expected);
}

#[test]
fn a_value_null_alone_empties_the_cell_keeps_its_format_and_asks_for_a_calculation() {
    let null = r#"{"op":"cell","sheet":"Report","at":"D3","value":null}"#;
    let (report, bytes) = written(&[OPEN, null, MODIFIED], &workbook());
    assert_eq!(report, result(3, 0));
    assert_eq!(
        row_3(&bytes),
        concat!(
            r#"<row r="3"><c r="B3" s="1"><v>5</v></c>"#,
            r#"<c r="D3" s="2"/></row>"#,
        )
    );
    assert_eq!(
        calc_pr(&bytes).as_deref(),
        Some(r#"<calcPr fullCalcOnLoad="1"/>"#)
    );
    // Under the targets of another application the cached values go too.
    let (_, other) = written(&[FOR_LIBREOFFICE, null, MODIFIED], &workbook());
    let sheet = entry(&other, "xl/worksheets/sheet1.xml");
    assert_eq!(
        between(&sheet, "<sheetData>", "</sheetData>"),
        concat!(
            r#"<sheetData><row r="1"><c r="A1"><f>1+1</f></c></row>"#,
            r#"<row r="3"><c r="B3" s="1"><v>5</v></c><c r="D3" s="2"/></row></sheetData>"#,
        )
    );
}

#[test]
fn the_overlays_of_the_parts_are_resolved_in_the_order_of_the_parts_not_of_the_ops() {
    // Both sheets have a cell with a cell format the styles part lacks (9 and
    // 8): the failure is the one of the first part, whichever op came first.
    let report = REPORT.replace(r#"<c r="B3" s="1">"#, r#"<c r="B3" s="9">"#);
    let other = REPORT.replace(r#"<c r="B3" s="1">"#, r#"<c r="B3" s="8">"#);
    let input = workbook_with(
        &[("Report", &report), ("Other", &other)],
        Some(STYLES),
        ("", false),
    );
    let cell =
        |sheet: &str| format!(r#"{{"op":"cell","sheet":"{sheet}","at":"B3","style":"Bold"}}"#);
    let (second, first) = (cell("Other"), cell("Report"));
    let (report, bytes) = run(&[OPEN, BOLD, &second, &first, MODIFIED], &input);
    let expected = json!({
        "ok": false,
        "failOn": "error",
        "counts": {"error": 0, "warn": 0, "notice": 0},
        "carriedCounts": {"error": 0, "warn": 0, "notice": 0},
        "error": {"code": "io", "message": "the styles part has no cell format 9", "detail": null},
        "diagnostics": [],
        "carriedDiagnostics": [],
        "stylesPart": null,
        "sheets": [],
    });
    assert_eq!((report, bytes), (expected, None));
}

#[test]
fn a_date_is_counted_in_the_date_system_of_the_workbook() {
    let date = r#"{"op":"cell","sheet":"Report","at":"B3","date":"1904-01-01"}"#;
    let properties = r#"<workbookPr date1904="1"/>"#;
    let input = workbook_with(&[("Report", REPORT)], Some(STYLES), (properties, false));
    let (report, bytes) = written(&[OPEN, date, MODIFIED], &input);
    assert_eq!(report, result(3, 0));
    assert_eq!(
        row_3(&bytes),
        concat!(
            r#"<row r="3"><c r="B3" s="1"><v>0</v></c>"#,
            r#"<c r="D3" s="2"><v>7</v></c></row>"#,
        )
    );
    let (_, bytes) = written(&[OPEN, date, MODIFIED], &workbook());
    assert_eq!(
        row_3(&bytes),
        concat!(
            r#"<row r="3"><c r="B3" s="1"><v>1462</v></c>"#,
            r#"<c r="D3" s="2"><v>7</v></c></row>"#,
        )
    );
}

#[test]
fn a_style_laid_over_a_cell_of_a_strict_workbook_with_no_styles_part_is_refused() {
    let cell = r#"{"op":"cell","sheet":"Report","at":"B3","style":"Bold"}"#;
    let strict = REPORT.replace(NS, "http://purl.oclc.org/ooxml/spreadsheetml/main");
    let input = workbook_with(&[("Report", &strict)], None, ("", true));
    let expected = stopped(json!({
        "code": "op_refused",
        "severity": "error",
        "message": "the Strict workbook has no styles part, and a Transitional one cannot be added to it",
        "args": {"reason": "styles_missing_strict", "op": "cell", "hint": ""},
        "location": {"line": 3, "pointer": ""},
    }));
    assert_eq!(found(&[OPEN, BOLD, cell, MODIFIED], &input), expected);
}

#[test]
fn a_null_style_is_a_type_fault_of_the_style_as_on_every_other_cell_op() {
    for replace in ["", r#","replaceFormat":true"#] {
        let cell = format!(
            r#"{{"op":"cell","sheet":"Report","at":"B3","value":1,"style":null{replace}}}"#
        );
        let expected = stopped(json!({
            "code": "op_invalid",
            "severity": "error",
            "message": "the op has a value that is not string",
            "args": {"reason": "wrong_type", "op": "cell", "hint": "string"},
            "location": {"line": 2, "pointer": ""},
        }));
        assert_eq!(
            found(&[OPEN, &cell, MODIFIED], &workbook()),
            expected,
            "{replace}"
        );
    }
}
