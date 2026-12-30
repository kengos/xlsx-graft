//! `removeDataValidation`: the worksheet part without the data validations
//! the op removes, and the ops that remove none.

use super::written::saved;
use super::{NS, OPEN, SAVE, assert_report, run};
use crate::support::{main_rels, rel_of, rels, zip, zip_entry};

const A: &str = r#"<dataValidation type="whole" sqref="A2:A5"><formula1>1</formula1><formula2>2</formula2></dataValidation>"#;
const B: &str =
    r#"<dataValidation type="list" sqref="B2:B5"><formula1>"a,b"</formula1></dataValidation>"#;
const C: &str = r#"<x14:dataValidation type="list"><x14:formula1><xm:f>Data!$A$1:$A$9</xm:f></x14:formula1><xm:sqref>C2:C5</xm:sqref></x14:dataValidation>"#;

/// The worksheet part of `Data` with the rules `plain` of SpreadsheetML
/// itself and `extension` of the x14 extension.
pub(super) fn part(plain: &[&str], extension: &[&str]) -> String {
    let list = |prefix: &str, rules: &[&str]| {
        let (count, body) = (rules.len(), rules.concat());
        format!(r#"<{prefix}dataValidations count="{count}">{body}</{prefix}dataValidations>"#)
    };
    let mut after = String::new();
    if !plain.is_empty() {
        after += &list("", plain);
    }
    if !extension.is_empty() {
        let list = list("x14:", extension);
        after += &format!(
            r#"<extLst><ext uri="{{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">{list}</ext></extLst>"#
        );
    }
    format!(r#"<worksheet xmlns="{NS}"><sheetData/>{after}</worksheet>"#)
}

/// A workbook of the worksheet `Data` whose part is `data`.
pub(super) fn holding(data: &str) -> Vec<u8> {
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
    zip(&[
        ("[Content_Types].xml", types),
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", &book),
        (
            "xl/_rels/workbook.xml.rels",
            &rels(&rel_of("rId1", kind, "worksheets/sheet1.xml")),
        ),
        ("xl/worksheets/sheet1.xml", data),
    ])
}

fn remove(range: &str) -> String {
    format!(r#"{{"op":"removeDataValidation","sheet":"Data","range":"{range}"}}"#)
}

/// The part of `Data` that the ops `ops` leave of the part with the rules
/// `A`, `B` and `C`.
fn left(ops: &[&str]) -> String {
    let input = holding(&part(&[A, B], &[C]));
    let mut lines = vec![OPEN];
    lines.extend(ops);
    lines.push(SAVE);
    saved(&lines, Some(&input), "xl/worksheets/sheet1.xml")
}

#[test]
fn the_data_validations_inside_the_range_are_removed_from_both_lists() {
    assert_eq!(left(&[&remove("A2:A5")]), part(&[B], &[C]));
    assert_eq!(left(&[&remove("C1:C9")]), part(&[A, B], &[]));
    assert_eq!(left(&[&remove("B2:C5")]), part(&[A], &[]));
    assert_eq!(left(&[&remove("A1:C9")]), part(&[], &[]));
}

#[test]
fn a_data_validation_the_session_added_is_removed_too() {
    let plain =
        r#"{"op":"dataValidation","sheet":"Data","range":"D2","type":"custom","formula":"1"}"#;
    let extension = r#"{"op":"dataValidation","sheet":"Data","range":"E2","type":"custom","formula":"Data!A1"}"#;
    let ops = [plain, extension, &remove("D1:E9")];
    assert_eq!(left(&ops), part(&[A, B], &[C]));
}

#[test]
fn a_session_that_removes_every_rule_of_a_sheet_writes_no_list() {
    let input = holding(&part(&[A], &[]));
    let (report, bytes) = run(&[OPEN, &remove("A1:A9"), SAVE], Some(&input));
    assert_eq!(report["ok"], true, "{report}");
    let written = zip_entry(&bytes.unwrap(), "xl/worksheets/sheet1.xml");
    assert_eq!(written.unwrap(), part(&[], &[]));
}

#[test]
fn a_range_that_holds_no_rule_or_part_of_one_is_refused() {
    let input = holding(&part(&[A, B], &[C]));
    let cases = [
        (
            remove("Z1"),
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"data_validation_missing","op":"removeDataValidation","hint":""},"location":{"line":2,"pointer":"/range"}}]}"#,
        ),
        (
            remove("A3"),
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"rule_partly_in_range","op":"removeDataValidation","hint":"A2:A5"},"location":{"line":2,"pointer":"/range"}}]}"#,
        ),
        (
            remove("C1:C3"),
            r#"{"ok":false,"diagnostics":[{"code":"op_refused","args":{"reason":"rule_partly_in_range","op":"removeDataValidation","hint":"C2:C5"},"location":{"line":2,"pointer":"/range"}}]}"#,
        ),
    ];
    for (op, expected) in cases {
        assert_report(&[OPEN, &op, SAVE], Some(&input), expected);
    }
}
