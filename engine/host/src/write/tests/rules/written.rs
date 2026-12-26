//! The data validations a session writes: the worksheet part of the saved
//! workbook, for a sheet the session added and for a sheet the workbook had.

use super::{ADD, CREATE, NS, OPEN, SAVE, run, workbook};
use crate::support::{main_rels, rel_of, rels, zip, zip_entry};
use serde_json::json;

/// The part `part` of the workbook that the session `lines` over `input`
/// saves; the session is `ok` and has no diagnostic.
pub(super) fn saved(lines: &[&str], input: Option<&[u8]>, part: &str) -> String {
    let (report, bytes) = run(lines, input);
    assert_eq!(
        (&report["ok"], &report["diagnostics"]),
        (&json!(true), &json!([])),
        "{report}"
    );
    zip_entry(&bytes.unwrap(), part).unwrap()
}

/// The start of the worksheet part of a sheet added that has no row.
pub(super) const ADDED_HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><dimension ref=\"A1\"/><sheetViews><sheetView workbookViewId=\"0\"/></sheetViews><sheetFormatPr defaultRowHeight=\"15\"/><sheetData/>";

/// The start of the `extLst` of the data validations of the x14 extension.
pub(super) const EXT_OPEN: &str = r#"<extLst><ext uri="{CCE6A557-97BC-4B89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">"#;

/// The four data validations of the examples of the ops, for the sheet
/// `sheet`: two without a sheet name in a formula, two with one.
fn examples(sheet: &str) -> [String; 4] {
    [
        r#"{"op":"dataValidation","sheet":"@","range":"C2:C500","type":"list","values":["Open","Shipped","Closed"],"alert":{"message":"Pick a status"}}"#,
        r#"{"op":"dataValidation","sheet":"@","range":"D2:D500","type":"list","formula":"Lists!$A$1:$A$20"}"#,
        r#"{"op":"dataValidation","sheet":"@","range":"E2:E500","type":"date","operator":"between","min":{"date":"2026-01-01"},"max":{"date":"2026-12-31"},"prompt":{"message":"Order date (2026)"}}"#,
        r#"{"op":"dataValidation","sheet":"@","range":"F2:F500","type":"whole","operator":"between","min":1,"max":{"formula":"Settings!$B$1"}}"#,
    ]
    .map(|line| line.replace('@', sheet))
}

/// The `dataValidations` and the `extLst` that [`examples`] are written as.
fn examples_xml() -> String {
    let plain = r#"<dataValidations count="2"><dataValidation type="list" allowBlank="1" showErrorMessage="1" error="Pick a status" sqref="C2:C500"><formula1>"Open,Shipped,Closed"</formula1></dataValidation><dataValidation type="date" allowBlank="1" showInputMessage="1" showErrorMessage="1" prompt="Order date (2026)" sqref="E2:E500"><formula1>46023</formula1><formula2>46387</formula2></dataValidation></dataValidations>"#;
    let extension = r#"<x14:dataValidations count="2"><x14:dataValidation type="list" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>Lists!$A$1:$A$20</xm:f></x14:formula1><xm:sqref>D2:D500</xm:sqref></x14:dataValidation><x14:dataValidation type="whole" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>1</xm:f></x14:formula1><x14:formula2><xm:f>Settings!$B$1</xm:f></x14:formula2><xm:sqref>F2:F500</xm:sqref></x14:dataValidation></x14:dataValidations>"#;
    format!("{plain}{EXT_OPEN}{extension}</ext></extLst>")
}

#[test]
fn a_list_of_a_named_sheet_has_show_drop_down_only_when_its_dropdown_is_false() {
    let shown = r#"{"op":"dataValidation","sheet":"S","range":"B2","type":"list","formula":"Lists!$A$1:$A$3","dropdown":true}"#;
    let hidden = r#"{"op":"dataValidation","sheet":"S","range":"B3","type":"list","formula":"Lists!$A$1:$A$3","dropdown":false}"#;
    let extension = r#"<x14:dataValidations count="2"><x14:dataValidation type="list" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>Lists!$A$1:$A$3</xm:f></x14:formula1><xm:sqref>B2</xm:sqref></x14:dataValidation><x14:dataValidation type="list" allowBlank="1" showDropDown="1" showErrorMessage="1"><x14:formula1><xm:f>Lists!$A$1:$A$3</xm:f></x14:formula1><xm:sqref>B3</xm:sqref></x14:dataValidation></x14:dataValidations>"#;
    assert_eq!(
        saved(
            &[CREATE, ADD, shown, hidden, SAVE],
            None,
            "xl/worksheets/sheet2.xml"
        ),
        format!("{ADDED_HEAD}{EXT_OPEN}{extension}</ext></extLst></worksheet>")
    );
}

#[test]
fn a_sheet_added_is_written_with_its_data_validations_and_those_that_name_a_sheet_in_x14() {
    let ops = examples("S");
    let mut lines = vec![CREATE, ADD];
    lines.extend(ops.iter().map(String::as_str));
    lines.push(SAVE);
    assert_eq!(
        saved(&lines, None, "xl/worksheets/sheet2.xml"),
        format!("{ADDED_HEAD}{}</worksheet>", examples_xml())
    );
}

#[test]
fn a_sheet_the_workbook_had_is_written_with_the_data_validations_added_to_it() {
    let ops = examples("data");
    let mut lines = vec![OPEN];
    lines.extend(ops.iter().map(String::as_str));
    lines.push(SAVE);
    let part = saved(&lines, Some(&workbook()), "xl/worksheets/sheet1.xml");
    assert_eq!(
        part,
        format!(
            r#"<worksheet xmlns="{NS}"><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>{}</worksheet>"#,
            examples_xml()
        )
    );
}

/// Each pair is the keys of a data validation of `B2`, and the element of
/// SpreadsheetML itself it is written as.
const PLAIN: [(&str, &str); 13] = [
    (
        r#""type":"whole","operator":"equal","value":-9007199254740992"#,
        r#"<dataValidation type="whole" operator="equal" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>-9007199254740992</formula1></dataValidation>"#,
    ),
    (
        r#""type":"decimal","operator":"greaterThanOrEqual","value":{"number":1.5},"allowBlank":false"#,
        r#"<dataValidation type="decimal" operator="greaterThanOrEqual" showErrorMessage="1" sqref="B2"><formula1>1.5</formula1></dataValidation>"#,
    ),
    (
        r#""type":"decimal","operator":"greaterThan","value":2"#,
        r#"<dataValidation type="decimal" operator="greaterThan" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>2</formula1></dataValidation>"#,
    ),
    (
        r#""type":"date","operator":"lessThan","value":{"datetime":"2026-01-01T12:00"},"alert":{"style":"warning"}"#,
        r#"<dataValidation type="date" errorStyle="warning" operator="lessThan" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>46023.5</formula1></dataValidation>"#,
    ),
    (
        r#""type":"time","operator":"notBetween","min":{"time":"00:00"},"max":{"time":"06:00:00"},"alert":{"style":"information","title":"Night","message":"Not at night"}"#,
        r#"<dataValidation type="time" errorStyle="information" operator="notBetween" allowBlank="1" showErrorMessage="1" errorTitle="Night" error="Not at night" sqref="B2"><formula1>0</formula1><formula2>0.25</formula2></dataValidation>"#,
    ),
    (
        r#""type":"textLength","operator":"lessThanOrEqual","value":20,"alert":{"show":false}"#,
        r#"<dataValidation type="textLength" operator="lessThanOrEqual" allowBlank="1" sqref="B2"><formula1>20</formula1></dataValidation>"#,
    ),
    (
        r#""type":"textLength","operator":"notEqual","value":0,"prompt":{"title":"Code","message":"Not empty"}"#,
        r#"<dataValidation type="textLength" operator="notEqual" allowBlank="1" showInputMessage="1" showErrorMessage="1" promptTitle="Code" prompt="Not empty" sqref="B2"><formula1>0</formula1></dataValidation>"#,
    ),
    (
        r#""type":"list","values":["a","b"],"dropdown":false"#,
        r#"<dataValidation type="list" allowBlank="1" showDropDown="1" showErrorMessage="1" sqref="B2"><formula1>"a,b"</formula1></dataValidation>"#,
    ),
    (
        r#""type":"list","formula":"$A$1:$A$9""#,
        r#"<dataValidation type="list" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>$A$1:$A$9</formula1></dataValidation>"#,
    ),
    (
        r#""type":"custom","formula":"COUNTIF($H:$H,H2)=1""#,
        r#"<dataValidation type="custom" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>COUNTIF($H:$H,H2)=1</formula1></dataValidation>"#,
    ),
    (
        r#""type":"whole","operator":"notBetween","min":{"formula":"A1"},"max":{"number":5}"#,
        r#"<dataValidation type="whole" operator="notBetween" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>A1</formula1><formula2>5</formula2></dataValidation>"#,
    ),
    (
        r#""type":"date","operator":"between","min":{"datetime":"2026-01-01T00:00"},"max":{"date":"2026-01-01"}"#,
        r#"<dataValidation type="date" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>46023</formula1><formula2>46023</formula2></dataValidation>"#,
    ),
    (
        r#""type":"time","operator":"equal","value":{"time":"12:00"}"#,
        r#"<dataValidation type="time" operator="equal" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>0.5</formula1></dataValidation>"#,
    ),
];

#[test]
fn each_type_operator_alert_and_prompt_is_written_as_its_attributes_and_formulas() {
    for (keys, element) in PLAIN {
        let op = format!(r#"{{"op":"dataValidation","sheet":"S","range":"B2",{keys}}}"#);
        assert_eq!(
            saved(&[CREATE, ADD, &op, SAVE], None, "xl/worksheets/sheet2.xml"),
            format!(
                r#"{ADDED_HEAD}<dataValidations count="1">{element}</dataValidations></worksheet>"#
            ),
            "{keys}"
        );
    }
}

#[test]
fn a_sheet_the_workbook_had_is_written_with_each_type_operator_alert_and_prompt() {
    for (keys, element) in PLAIN {
        let op = format!(r#"{{"op":"dataValidation","sheet":"Data","range":"B2",{keys}}}"#);
        assert_eq!(
            saved(
                &[OPEN, &op, SAVE],
                Some(&workbook()),
                "xl/worksheets/sheet1.xml"
            ),
            format!(
                r#"<worksheet xmlns="{NS}"><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><dataValidations count="1">{element}</dataValidations></worksheet>"#
            ),
            "{keys}"
        );
    }
}

#[test]
fn a_decimal_bound_past_the_64_bit_range_is_written_rounded() {
    let op = r#"{"op":"dataValidation","sheet":"S","range":"B2","type":"decimal","operator":"between","min":-9223372036854775809,"max":18446744073709551616}"#;
    let element = r#"<dataValidation type="decimal" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>-9223372036854776000</formula1><formula2>18446744073709552000</formula2></dataValidation>"#;
    assert_eq!(
        saved(&[CREATE, ADD, op, SAVE], None, "xl/worksheets/sheet2.xml"),
        format!(
            r#"{ADDED_HEAD}<dataValidations count="1">{element}</dataValidations></worksheet>"#
        )
    );
}

#[test]
fn a_formula_of_a_rule_in_x14_names_the_rules_sheet_as_the_workbook_spells_it() {
    let op = |sheet: &str| {
        format!(
            r#"{{"op":"dataValidation","sheet":"{sheet}","range":"B2","type":"custom","formula":"COUNTIF(Lists!$A:$A,H2)>0"}}"#
        )
    };
    let element = |formula: &str| {
        format!(
            r#"{EXT_OPEN}<x14:dataValidations count="1"><x14:dataValidation type="custom" allowBlank="1" showErrorMessage="1"><x14:formula1><xm:f>{formula}</xm:f></x14:formula1><xm:sqref>B2</xm:sqref></x14:dataValidation></x14:dataValidations></ext></extLst></worksheet>"#
        )
    };
    let added = r#"{"op":"addSheet","name":"My Data"}"#;
    assert_eq!(
        saved(
            &[CREATE, added, &op("MY DATA"), SAVE],
            None,
            "xl/worksheets/sheet2.xml"
        ),
        format!(
            "{ADDED_HEAD}{}",
            element("COUNTIF(Lists!$A:$A,'My Data'!H2)&gt;0")
        )
    );
    let part = saved(
        &[OPEN, &op("DATA"), SAVE],
        Some(&workbook()),
        "xl/worksheets/sheet1.xml",
    );
    let expected = element("COUNTIF(Lists!$A:$A,Data!H2)&gt;0");
    assert!(part.ends_with(&format!("</sheetData>{expected}")), "{part}");
}

/// An opened workbook of the worksheet `Data` that counts dates from 1904.
fn workbook_1904() -> Vec<u8> {
    let book = format!(
        r#"<workbook xmlns="{NS}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><workbookPr date1904="1"/><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
    let data = format!(r#"<worksheet xmlns="{NS}"><sheetData/></worksheet>"#);
    zip(&[
        ("[Content_Types].xml", types),
        ("_rels/.rels", &main_rels()),
        ("xl/workbook.xml", &book),
        (
            "xl/_rels/workbook.xml.rels",
            &rels(&rel_of("rId1", kind, "worksheets/sheet1.xml")),
        ),
        ("xl/worksheets/sheet1.xml", &data),
    ])
}

#[test]
fn a_date_of_a_bound_is_written_as_its_serial_number_in_the_date_system_of_the_workbook() {
    let element = r#"<dataValidations count="1"><dataValidation type="date" operator="equal" allowBlank="1" showErrorMessage="1" sqref="B2"><formula1>44561</formula1></dataValidation></dataValidations></worksheet>"#;
    let add = r#"{"op":"addSheet","name":"New"}"#;
    for (sheet, part) in [
        ("Data", "xl/worksheets/sheet1.xml"),
        ("New", "xl/worksheets/sheet2.xml"),
    ] {
        let op = format!(
            r#"{{"op":"dataValidation","sheet":"{sheet}","range":"B2","type":"date","operator":"equal","value":{{"date":"2026-01-01"}}}}"#
        );
        let written = saved(&[OPEN, add, &op, SAVE], Some(&workbook_1904()), part);
        assert!(written.ends_with(element), "{written}");
    }
}
