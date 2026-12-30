//! Unit tests for the list of defined names: `defined_names` and
//! `defined_names_path`, the JSON of the view and the text of
//! [`DefinedNamesText`], on workbooks the tests build, on the limits of the
//! list and on a workbook that cannot be read a second time.

mod failures;
mod limits;

use super::{DefinedNames, DefinedNamesRequest, DefinedNamesText, NameText, defined_names};
use crate::policy::limits::HostLimits;
use crate::support::{json, main_rels, package, rel_of, rels};
use crate::view::View;
use serde_json::{Value, json};
use std::io::Cursor;

/// The prefix of the Transitional relationship types.
const TYPES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The workbook part of the worksheets `sheets`, each name as the XML of the
/// attribute writes it, whose `definedNames` holds `names`.
fn workbook_part(sheets: &[&str], names: &str) -> String {
    let tags: String = (sheets.iter().zip(1..))
        .map(|(name, n)| format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#))
        .collect();
    format!(
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{TYPES}"><sheets>{tags}</sheets><definedNames>{names}</definedNames></workbook>"#
    )
}

/// The package of the workbook of [`workbook_part`].
fn workbook(sheets: &[&str], names: &str) -> Vec<u8> {
    let related: String = (1..=sheets.len())
        .map(|n| {
            let target = format!("sheets/sheet{n}.xml");
            rel_of(&format!("rId{n}"), &format!("{TYPES}/worksheet"), &target)
        })
        .collect();
    let parts: Vec<String> = (1..=sheets.len())
        .map(|n| format!("xl/sheets/sheet{n}.xml"))
        .collect();
    let (main, workbook_rels) = (main_rels(), rels(&related));
    let workbook = workbook_part(sheets, names);
    let mut entries = vec![
        ("_rels/.rels", main.as_str()),
        ("xl/workbook.xml", workbook.as_str()),
        ("xl/_rels/workbook.xml.rels", workbook_rels.as_str()),
    ];
    entries.extend(parts.iter().map(|path| (path.as_str(), "<x/>")));
    package(&entries)
}

/// A `definedName` of the whole workbook.
fn defined(name: &str, formula: &str) -> String {
    format!(r#"<definedName name="{name}">{formula}</definedName>"#)
}

/// The view of the workbook `bytes` for `name`, its names written as `text`
/// says, under `limits`.
fn view_of(
    bytes: Vec<u8>,
    name: Option<&str>,
    text: NameText,
    limits: &HostLimits,
) -> View<DefinedNames> {
    let request = DefinedNamesRequest { name, text };
    defined_names(Cursor::new(bytes), &request, limits)
}

/// The view of the workbook of the sheet `Data` and `names`, its names exact.
fn listed(names: &str) -> View<DefinedNames> {
    view_of(
        workbook(&["Data"], names),
        None,
        NameText::Exact,
        &HostLimits::default(),
    )
}

/// The JSON of `view`, without the `origin` of each diagnostic, which is
/// outside the contract.
fn to_json(view: &View<DefinedNames>) -> Value {
    let mut value = json(&view.to_json().unwrap());
    for diagnostic in value["diagnostics"].as_array_mut().unwrap() {
        diagnostic.as_object_mut().unwrap().remove("origin");
    }
    value
}

/// A listed name of the whole workbook with its formula.
fn of_book(name: &str, formula: &str) -> Value {
    json!({ "name": name, "scope": null, "sheetIndex": null, "formula": formula, "hidden": false })
}

/// A listed name of the whole workbook whose formula is left out for `reason`.
fn omitted(name: &str, reason: &str) -> Value {
    json!({ "name": name, "scope": null, "sheetIndex": null, "formulaOmitted": reason, "hidden": false })
}

#[test]
fn the_view_is_the_names_in_order_with_their_sheets_and_truncated() {
    let names = r##"<definedName name="Rate" localSheetId="0">Data!$A$1</definedName>
        <definedName name="Gone" localSheetId="7" hidden="true">#REF!</definedName>
        <definedName name="Empty"/>
        <definedName name="Lines">1&#9;+&#10;2&#13;</definedName>"##;
    assert_eq!(
        to_json(&listed(names)),
        json!({
            "ok": true,
            "error": null,
            "diagnostics": [],
            "definedNames": [
                { "name": "Rate", "scope": "Data", "sheetIndex": 0, "formula": "Data!$A$1", "hidden": false },
                { "name": "Gone", "scope": null, "sheetIndex": 7, "formula": "#REF!", "hidden": true },
                of_book("Empty", ""),
                of_book("Lines", "1\t+\n2\r"),
            ],
            "truncated": false,
        })
    );
}

#[test]
fn a_formula_too_long_and_unsafe_is_left_out_as_too_long() {
    // 4,096 characters of two UTF-16 code units each are 8,192 code units.
    let fits = "\u{1f600}".repeat(4_096);
    let long = format!("{fits}a");
    let long_and_unsafe = format!("{}_x202E_", "a".repeat(8_192));
    let names = [
        defined("Fits", &fits),
        defined("Long", &long),
        defined("LongUnsafe", &long_and_unsafe),
        defined("Unsafe", "\"_x202E_\""),
    ]
    .concat();
    assert_eq!(
        to_json(&listed(&names))["definedNames"],
        json!([
            of_book("Fits", &fits),
            omitted("Long", "tooLong"),
            omitted("LongUnsafe", "tooLong"),
            omitted("Unsafe", "unsafeCharacters"),
        ])
    );
}

#[test]
fn a_formula_past_the_policys_bytes_is_too_long() {
    let policy = crate::Policy::read(crate::Input::Bytes(br#"{"maxFormulaBytes": 8}"#)).unwrap();
    let names = [defined("A", "12345678"), defined("B", "123456789")].concat();
    let view = view_of(
        workbook(&["Data"], &names),
        None,
        NameText::Exact,
        policy.limits(),
    );
    assert_eq!(
        to_json(&view)["definedNames"],
        json!([of_book("A", "12345678"), omitted("B", "tooLong")])
    );
}

#[test]
fn a_definition_that_cannot_be_listed_sets_truncated_and_the_others_are_listed() {
    let fits = "\u{1f600}".repeat(127) + "a";
    let long = "\u{1f600}".repeat(128);
    for left_out in [
        r#"<definedName name="A" localSheetId="x">1</definedName>"#.to_owned(),
        r#"<definedName name="A"><x/></definedName>"#.to_owned(),
        defined(&long, "1"),
    ] {
        let names = [left_out.clone(), defined(&fits, "2")].concat();
        let value = to_json(&listed(&names));
        assert_eq!(value["definedNames"], json!([of_book(&fits, "2")]));
        assert_eq!(value["truncated"], true, "{left_out}");
    }
}

#[test]
fn with_a_name_truncated_counts_only_definitions_of_the_name() {
    let names = [
        r#"<definedName name="Bad" localSheetId="x">1</definedName>"#.to_owned(),
        defined("Kept", "2"),
    ]
    .concat();
    let under = |name: &str| {
        let bytes = workbook(&["Data"], &names);
        to_json(&view_of(
            bytes,
            Some(name),
            NameText::Exact,
            &HostLimits::default(),
        ))
    };
    assert_eq!(under("kept")["definedNames"], json!([of_book("Kept", "2")]));
    assert_eq!(under("kept")["truncated"], false);
    assert_eq!(under("bad")["definedNames"], json!([]));
    assert_eq!(under("bad")["truncated"], true);
}

#[test]
fn quoted_names_and_scopes_are_tidied_and_marked() {
    let names = r#"<definedName name="N&#x200F;" localSheetId="0">1</definedName>"#;
    let bytes = workbook(&["S&#x200F;"], names);
    let view = view_of(bytes, None, NameText::Quoted, &HostLimits::default());
    assert_eq!(
        to_json(&view)["definedNames"],
        json!([{
            "name": "N", "nameTidied": true, "scope": "S", "scopeTidied": true,
            "sheetIndex": 0, "formula": "1", "hidden": false,
        }])
    );
}

#[test]
fn the_text_is_a_table_and_says_what_was_left_out() {
    let names = [
        defined("a|b", "\"x|y\""),
        defined("Long", &"1".repeat(1_001)),
        r#"<definedName name="Bad" localSheetId="x">1</definedName>"#.to_owned(),
    ]
    .concat();
    let cut = format!("={}…", "1".repeat(1_000));
    assert_eq!(
        DefinedNamesText(&listed(&names)).to_string(),
        format!(
            "| name | sheetIndex | formula | state |\n\
             | --- | --- | --- | --- |\n\
             | a\\|b | - | =\"x\\|y\" | visible |\n\
             | Long | - | {cut} | visible |\n\
             More defined names were left out.\n\
             2 defined names, 0 errors, 0 warnings, 0 notices — ok\n"
        )
    );
}
