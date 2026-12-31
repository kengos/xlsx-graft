//! `setDefinedName` and `removeDefinedName` on an opened workbook, end to end
//! through the public functions: the whole `definedNames` element of the
//! workbook written, for a definition whose name the file writes with a
//! `_xHHHH_` escape and for several definitions of one name in one scope.

use super::ops;
use crate::support::{main_rels, played, rel_of, rels, zip, zip_entry};

/// A workbook of the sheets `A` and `B` with the `definedName` elements
/// `names`.
pub(super) fn book(names: &str) -> Vec<u8> {
    let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let sheets = [
        rel_of("rId1", kind, "worksheets/sheet1.xml"),
        rel_of("rId2", kind, "worksheets/sheet2.xml"),
    ];
    let workbook = format!(
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="A" sheetId="1" r:id="rId1"/><sheet name="B" sheetId="2" r:id="rId2"/></sheets><definedNames>{names}</definedNames></workbook>"#
    );
    let sheet = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#;
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
    zip(&[
        ("[Content_Types].xml", types),
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", &workbook),
        ("xl/_rels/workbook.xml.rels", &rels(&sheets.concat())),
        ("xl/worksheets/sheet1.xml", sheet),
        ("xl/worksheets/sheet2.xml", sheet),
    ])
}

/// What is between the `sheets` element and the end of the workbook part
/// after `op` ran on the workbook of `names`. The session may leave a notice:
/// the workbook of several definitions of one name has one for each before
/// the last.
pub(super) fn after(names: &str, op: &str) -> String {
    let lines = [r#"{"op":"open"}"#, op, r#"{"op":"save"}"#];
    let (report, bytes) = played(&ops(&lines), Some(&book(names)));
    assert_eq!(report["ok"], true, "{report}");
    let part = zip_entry(&bytes.unwrap(), "xl/workbook.xml").unwrap();
    let (_, rest) = part.split_once("</sheets>").unwrap();
    rest.strip_suffix("</workbook>").unwrap().to_owned()
}

const ESCAPED: &str = r#"<definedName name="R_x0061_te" comment="c">1</definedName><definedName name="Ke_x0065_p">2</definedName>"#;

#[test]
fn set_defined_name_replaces_a_definition_whose_name_is_written_with_an_escape() {
    assert_eq!(
        after(
            ESCAPED,
            r#"{"op":"setDefinedName","name":"Rate","formula":"9"}"#
        ),
        r#"<definedNames><definedName name="Rate" comment="c">9</definedName><definedName name="Ke_x0065_p">2</definedName></definedNames>"#
    );
}

#[test]
fn remove_defined_name_removes_a_definition_whose_name_is_written_with_an_escape() {
    assert_eq!(
        after(ESCAPED, r#"{"op":"removeDefinedName","name":"rate"}"#),
        r#"<definedNames><definedName name="Ke_x0065_p">2</definedName></definedNames>"#
    );
}

/// Three definitions of the workbook's `Total`, and one of the sheet `A`'s.
const REPEATED: &str = r#"<definedName name="Total">1</definedName><definedName name="T_x006F_tal">2</definedName><definedName name="Total" localSheetId="0">3</definedName><definedName name="TOTAL">4</definedName><definedName name="Other">5</definedName>"#;

#[test]
fn set_defined_name_replaces_the_last_of_several_definitions_which_excel_keeps() {
    assert_eq!(
        after(
            REPEATED,
            r#"{"op":"setDefinedName","name":"Total","formula":"9"}"#
        ),
        r#"<definedNames><definedName name="Total">1</definedName><definedName name="T_x006F_tal">2</definedName><definedName name="Total" localSheetId="0">3</definedName><definedName name="Total">9</definedName><definedName name="Other">5</definedName></definedNames>"#
    );
}

#[test]
fn remove_defined_name_removes_every_definition_of_the_name_in_the_scope() {
    assert_eq!(
        after(REPEATED, r#"{"op":"removeDefinedName","name":"Total"}"#),
        r#"<definedNames><definedName name="Total" localSheetId="0">3</definedName><definedName name="Other">5</definedName></definedNames>"#
    );
}
