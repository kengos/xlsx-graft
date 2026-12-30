//! Unit tests for the sheet list: `sheets` and `sheets_path`, the JSON of
//! the view and the text of [`SheetListText`], on workbooks the tests build
//! and on a path that cannot be read.

use super::{SheetList, SheetListText, sheets, sheets_path};
use crate::policy::limits::HostLimits;
use crate::support::{FIXTURES, json, main_rels, package, rel_of, rels};
use crate::view::View;
use crate::{Input, Policy};
use serde_json::{Value, json};
use std::io::Cursor;
use std::path::Path;

/// The prefix of the Transitional relationship types.
const TYPES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A sheet of a workbook a test builds: its `name` as the XML of the
/// attribute writes it, the type of its relationship (`None`: its `r:id`
/// names no relationship) and its `state` (`None`: left out).
type Tag<'a> = (&'a str, Option<String>, Option<&'a str>);

/// The package of a workbook of `sheets`.
fn workbook(sheets: &[Tag<'_>]) -> Vec<u8> {
    let mut tags = String::new();
    let mut related = String::new();
    for ((name, kind, state), n) in sheets.iter().zip(1..) {
        let state = state.map_or(String::new(), |state| format!(r#" state="{state}""#));
        tags.push_str(&format!(
            r#"<sheet name="{name}" sheetId="{n}"{state} r:id="rId{n}"/>"#
        ));
        if let Some(kind) = kind {
            let target = format!("sheets/sheet{n}.xml");
            related.push_str(&rel_of(&format!("rId{n}"), kind, &target));
        }
    }
    let workbook = format!(
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{TYPES}"><sheets>{tags}</sheets></workbook>"#
    );
    let parts: Vec<String> = (1..=sheets.len())
        .map(|n| format!("xl/sheets/sheet{n}.xml"))
        .collect();
    let main = main_rels();
    let workbook_rels = rels(&related);
    let mut entries = vec![
        ("_rels/.rels", main.as_str()),
        ("xl/workbook.xml", workbook.as_str()),
        ("xl/_rels/workbook.xml.rels", workbook_rels.as_str()),
    ];
    for (path, (_, kind, _)) in parts.iter().zip(sheets) {
        if kind.is_some() {
            entries.push((path.as_str(), "<x/>"));
        }
    }
    package(&entries)
}

/// The relationship type of a sheet of the kind `kind`.
fn of_kind(kind: &str) -> Option<String> {
    Some(format!("{TYPES}/{kind}"))
}

/// The view of the workbook of `sheets` under the default limits.
fn listed(sheets_of: &[Tag<'_>]) -> View<SheetList> {
    sheets(Cursor::new(workbook(sheets_of)), &HostLimits::default())
}

/// The JSON of `view`, without the `origin` of each diagnostic, which is
/// outside the contract.
fn to_json(view: &View<SheetList>) -> Value {
    let mut value = json(&view.to_json().unwrap());
    for diagnostic in value["diagnostics"].as_array_mut().unwrap() {
        diagnostic.as_object_mut().unwrap().remove("origin");
    }
    value
}

#[test]
fn every_kind_and_state_is_listed_in_the_order_of_the_workbook() {
    let macrosheet = "http://schemas.microsoft.com/office/2006/relationships/xlMacrosheet";
    let view = listed(&[
        ("Data", of_kind("worksheet"), None),
        ("Chart", of_kind("chartsheet"), Some("veryHidden")),
        ("Lost", None, Some("hidden")),
        ("Dialog", of_kind("dialogsheet"), None),
        ("Macro", Some(macrosheet.to_owned()), None),
    ]);
    let sheet = |index: usize, name: &str, kind: &str, state: &str| json!({ "index": index, "name": name, "kind": kind, "state": state });
    assert_eq!(
        to_json(&view),
        json!({
            "ok": false,
            "error": null,
            "diagnostics": [{
                "code": "sheet_relationship_missing",
                "severity": "error",
                "message": "the sheet's relationship rId3 is not a relationship of the workbook to a part, so the sheet has no part",
                "args": { "relationshipId": "rId3" },
                "location": { "part": "/xl/workbook.xml" },
                "decidedBy": { "kind": "standard", "ref": "ECMA-376-1:2016 §18.2.19" },
                "fix": { "in": "workbook", "text": "save the workbook again from Excel" },
            }],
            "sheets": [
                sheet(0, "Data", "worksheet", "visible"),
                sheet(1, "Chart", "chartsheet", "veryHidden"),
                sheet(2, "Lost", "unknown", "hidden"),
                sheet(3, "Dialog", "dialogsheet", "visible"),
                sheet(4, "Macro", "macrosheet", "visible"),
            ],
        })
    );
    assert_eq!(
        SheetListText(&view).to_string(),
        "| index | name | kind | state |\n\
         | --- | --- | --- | --- |\n\
         | 0 | Data | worksheet | visible |\n\
         | 1 | Chart | chartsheet | veryHidden |\n\
         | 2 | Lost | unknown | hidden |\n\
         | 3 | Dialog | dialogsheet | visible |\n\
         | 4 | Macro | macrosheet | visible |\n\
         \n\
         error\n  \
         sheet_relationship_missing /xl/workbook.xml — the sheet's relationship rId3 is not a relationship of the workbook to a part, so the sheet has no part\n    \
         fix: save the workbook again from Excel\n\
         5 sheets, 1 error, 0 warnings, 0 notices — not ok\n"
    );
}

#[test]
fn the_text_of_one_sheet_says_sheet_in_the_singular() {
    let view = listed(&[("Data", of_kind("worksheet"), None)]);
    assert_eq!(
        SheetListText(&view).to_string(),
        "| index | name | kind | state |\n\
         | --- | --- | --- | --- |\n\
         | 0 | Data | worksheet | visible |\n\
         1 sheet, 0 errors, 0 warnings, 0 notices — ok\n"
    );
}

#[test]
fn a_name_too_long_or_with_unsafe_characters_is_tidied_and_marked() {
    // A tab, a right-to-left override, a vertical bar and a backslash; a
    // name of 200 characters; a name of 201.
    let (kept, long) = ("k".repeat(200), "x".repeat(201));
    let view = listed(&[
        ("a&#9;b&#x202E;c|d\\e", of_kind("worksheet"), None),
        (&kept, of_kind("worksheet"), None),
        (&long, of_kind("worksheet"), None),
    ]);
    let cut = format!("{}…", "x".repeat(200));
    assert_eq!(
        to_json(&view)["sheets"],
        json!([
            { "index": 0, "name": "abc|d\\e", "nameTidied": true, "kind": "worksheet", "state": "visible" },
            { "index": 1, "name": kept, "kind": "worksheet", "state": "visible" },
            { "index": 2, "name": cut, "nameTidied": true, "kind": "worksheet", "state": "visible" },
        ])
    );
    assert_eq!(
        SheetListText(&view).to_string(),
        format!(
            "| index | name | kind | state |\n\
             | --- | --- | --- | --- |\n\
             | 0 | abc\\|d\\\\e | worksheet | visible |\n\
             | 1 | {kept} | worksheet | visible |\n\
             | 2 | {cut} | worksheet | visible |\n\
             3 sheets, 0 errors, 0 warnings, 0 notices — ok\n"
        )
    );
}

#[test]
fn a_workbook_that_cannot_be_read_lists_no_sheet_and_says_why() {
    let view = sheets(Cursor::new(b"not a zip".to_vec()), &HostLimits::default());
    let message = "the workbook cannot be read; the diagnostics say why";
    assert_eq!(
        to_json(&view),
        json!({
            "ok": false,
            "error": { "code": "workbook_unreadable", "message": message },
            "diagnostics": [{
                "code": "not_a_zip",
                "severity": "error",
                "message": "the file is not a zip, so it is not an xlsx package",
                "args": {},
                "location": {},
                "decidedBy": { "kind": "standard", "ref": "ECMA-376-2:2021 §7.3.1" },
                "fix": { "in": "workbook", "text": "save the file again as an Excel workbook (.xlsx)" },
            }],
            "sheets": [],
        })
    );
    assert_eq!(
        SheetListText(&view).to_string(),
        "could not read: the workbook cannot be read; the diagnostics say why\n\
         \n\
         error\n  \
         not_a_zip — the file is not a zip, so it is not an xlsx package\n    \
         fix: save the file again as an Excel workbook (.xlsx)\n\
         0 sheets, 1 error, 0 warnings, 0 notices — not ok\n"
    );
}

#[test]
fn a_path_that_is_not_a_regular_file_is_an_io_error() {
    let view = sheets_path(Path::new(FIXTURES), &HostLimits::default());
    let message = format!("{FIXTURES} is not a regular file");
    assert_eq!(
        to_json(&view),
        json!({
            "ok": false,
            "error": { "code": "io", "message": message },
            "diagnostics": [],
            "sheets": [],
        })
    );
    assert_eq!(
        SheetListText(&view).to_string(),
        format!("could not read: {message}\n0 sheets, 0 errors, 0 warnings, 0 notices — not ok\n")
    );
}

#[test]
fn a_path_to_a_workbook_lists_its_sheets() {
    let path = format!("{FIXTURES}/pivot.xlsx");
    let view = sheets_path(Path::new(&path), &HostLimits::default());
    assert_eq!(
        to_json(&view)["sheets"],
        json!([
            { "index": 0, "name": "Pivot", "kind": "worksheet", "state": "visible" },
            { "index": 1, "name": "Data", "kind": "worksheet", "state": "visible" },
        ])
    );
}

#[test]
fn the_limit_of_diagnostics_is_the_policys() {
    let policy = Policy::read(Input::Bytes(br#"{"maxDiagnostics": 1}"#)).unwrap();
    let bytes = workbook(&[("A", None, None), ("B", None, None)]);
    let view = sheets(Cursor::new(bytes), policy.limits());
    let codes: Vec<&str> = (view.diagnostics.iter())
        .map(|record| record.diagnostic.code().as_str())
        .collect();
    assert_eq!(
        codes,
        ["sheet_relationship_missing", "diagnostics_truncated"]
    );
}
