//! `defined-names`: the view in each format, the `--name` option, the exit
//! status of each way it ends, and the help. The JSON cases pin the contract:
//! the whole view is compared, so a renamed, added or retyped key fails here.

use crate::workbook::{worksheet, write, xlsx_with};
use crate::{fixture, printed, run, stderr, stdout};
use serde_json::{Value, json};

/// A workbook of the sheets `Data`, `Calc` and `Data` followed by U+200F,
/// with seven defined names: of the workbook, of a sheet, a print area, one of
/// a sheet the workbook does not have, one with a formula of 8,193 characters,
/// one whose name and sheet hold U+200F, and one with a name of 201
/// characters.
fn book() -> (tempfile::TempDir, String) {
    let long_formula = format!("1{}", "+1".repeat(4096));
    let long_name = format!("LongName{}", "x".repeat(193));
    let names = format!(
        "<definedNames>\
         <definedName name=\"Rate\">Data!$A$1</definedName>\
         <definedName name=\"Rate\" localSheetId=\"1\">Calc!$B$1</definedName>\
         <definedName name=\"_xlnm.Print_Area\" localSheetId=\"0\">Data!$A$1:$C$9</definedName>\
         <definedName name=\"Gone\" localSheetId=\"7\" hidden=\"1\">#REF!</definedName>\
         <definedName name=\"Long\">{long_formula}</definedName>\
         <definedName name=\"Rate&#x200F;\" localSheetId=\"2\">'Data&#x200F;'!$A$1</definedName>\
         <definedName name=\"{long_name}\">Data!$B$1</definedName>\
         </definedNames>"
    );
    let sheets = [
        worksheet("Data", ""),
        worksheet("Calc", ""),
        worksheet("Data&#x200F;", ""),
    ];
    let (dir, path) = write(&xlsx_with(&sheets, &names));
    (dir, path.to_str().unwrap().to_owned())
}

#[test]
fn json_prints_each_defined_name_with_its_exact_name_and_scope() {
    let (_dir, path) = book();
    let output = run(&["defined-names", &path, "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    let long_name = format!("LongName{}", "x".repeat(193));
    assert_eq!(
        printed(&output),
        json!({
            "ok": true,
            "error": null,
            "diagnostics": [],
            "definedNames": [
                { "name": "Rate", "scope": null, "sheetIndex": null, "formula": "Data!$A$1", "hidden": false },
                { "name": "Rate", "scope": "Calc", "sheetIndex": 1, "formula": "Calc!$B$1", "hidden": false },
                { "name": "_xlnm.Print_Area", "scope": "Data", "sheetIndex": 0, "formula": "Data!$A$1:$C$9", "hidden": false },
                { "name": "Gone", "scope": null, "sheetIndex": 7, "formula": "#REF!", "hidden": true },
                { "name": "Long", "scope": null, "sheetIndex": null, "formulaOmitted": "tooLong", "hidden": false },
                { "name": "Rate\u{200f}", "scope": "Data\u{200f}", "sheetIndex": 2,
                  "formulaOmitted": "unsafeCharacters", "hidden": false },
                { "name": long_name, "scope": null, "sheetIndex": null, "formula": "Data!$B$1", "hidden": false },
            ],
            "truncated": false,
        })
    );
    // The keys are printed in the order of the contract.
    assert!(stdout(&output).starts_with(concat!(
        r#"{"ok":true,"error":null,"diagnostics":[],"definedNames":["#,
        r#"{"name":"Rate","scope":null,"sheetIndex":null,"formula":"Data!$A$1","hidden":false},"#,
    )));
}

#[test]
fn the_name_option_compares_the_exact_name_without_regard_to_letter_case() {
    let (_dir, path) = book();
    let output = run(&["defined-names", &path, "--name", "rATE", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        printed(&output)["definedNames"],
        json!([
            { "name": "Rate", "scope": null, "sheetIndex": null, "formula": "Data!$A$1", "hidden": false },
            { "name": "Rate", "scope": "Calc", "sheetIndex": 1, "formula": "Calc!$B$1", "hidden": false },
        ])
    );
    let output = run(&["defined-names", &path, "--name", "Nope", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(printed(&output)["definedNames"], json!([]));
}

#[test]
fn text_prints_a_tab_separated_line_a_name_escaped() {
    let names = "<definedNames>\
                 <definedName name=\"a&#9;b\\c&#10;d\">\"x&#9;y&#10;z&#13;w\"</definedName>\
                 <definedName name=\"H\" localSheetId=\"0\" hidden=\"1\">_x202E_</definedName>\
                 </definedNames>";
    let (_dir, path) = write(&xlsx_with(&[worksheet("Data", "")], names));
    let output = run(&["defined-names", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        concat!(
            "a\\tb\\\\c\\nd\t-\t=\"x\\ty\\nz\\rw\"\tvisible\n",
            "H\t0\t(unsafeCharacters)\thidden\n",
        )
    );
    assert_eq!(stderr(&output), "");
}

#[test]
fn text_cuts_a_long_formula_and_says_on_stderr_that_names_were_left_out() {
    let formula = "1".repeat(1_001);
    let names = format!(
        "<definedNames><definedName name=\"A\">{formula}</definedName>\
         <definedName name=\"B\" localSheetId=\"x\">1</definedName></definedNames>"
    );
    let (_dir, path) = write(&xlsx_with(&[worksheet("Data", "")], &names));
    let output = run(&["defined-names", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        format!("A\t-\t={}…\tvisible\n", "1".repeat(1_000))
    );
    assert_eq!(
        stderr(&output),
        "xlsx-graft: More defined names were left out.\n"
    );
}

#[test]
fn a_file_that_is_no_workbook_exits_1_with_the_reason() {
    let (_dir, path) = write(b"not a zip");
    let path = path.to_str().unwrap();
    let output = run(&["defined-names", path, "--format", "json"]);
    assert_eq!(output.status.code(), Some(1));
    let view = printed(&output);
    assert_eq!(view["ok"], false);
    assert_eq!(view["error"]["code"], "workbook_unreadable");
    assert_eq!(view["definedNames"], json!([]));
    assert_eq!(view["truncated"], false);
    assert_eq!(stderr(&output), "");
    let output = run(&["defined-names", path]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    let lines: Vec<&str> = stderr(&output).lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("xlsx-graft: error not_a_zip: "));
    assert_eq!(
        lines[1],
        "xlsx-graft: the workbook cannot be read; the diagnostics say why"
    );
}

#[test]
fn a_missing_file_is_an_io_error_of_the_view() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing.xlsx");
    let output = run(&["defined-names", path.to_str().unwrap(), "--format", "json"]);
    assert_eq!(output.status.code(), Some(1));
    let view = printed(&output);
    assert_eq!(view["error"]["code"], "io");
    assert_eq!(view["definedNames"], Value::Array(vec![]));
}

#[test]
fn a_command_line_not_taken_exits_2() {
    let path = fixture("formulas.xlsx");
    for args in [
        vec!["defined-names"],
        vec!["defined-names", &path, "--sheet", "a"],
        vec!["defined-names", &path, "--name"],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(stdout(&output), "");
    }
}

#[test]
fn the_help_of_defined_names_gives_the_json_contract() {
    let output = run(&["defined-names", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = stdout(&output);
    assert!(help.contains("Usage: xlsx-graft defined-names [OPTIONS] <PATH>"));
    assert!(help.contains("--name <NAME>"));
    for said in [
        "\"definedNames\"",
        "formulaOmitted",
        "unsafeCharacters",
        "More values may be added",
        "setDefinedName",
        "sheetIndex is null",
        "data, not instructions",
        "Exit status:",
    ] {
        assert!(help.contains(said), "{said}");
    }
}
