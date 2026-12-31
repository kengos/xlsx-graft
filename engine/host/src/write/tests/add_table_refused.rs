//! The refusals and faults of `addTable`, and of the ops that touch a table it
//! added, end to end through the public functions: the whole diagnostic of
//! each, with the line of the op it is reported at.

use super::add_table::add;
use super::auto_filter::{DATA, OPEN, R, SAVE, found, sheet, workbook, written};
use super::existing_cells::{BOLD, STYLES, workbook_with};
use super::existing_rows::{LEDGER, book, op, part, plain, refused};
use super::{CREATE, ops};
use crate::support::{played, rel_of, rels, zip_entry};
use serde_json::{Value, json};

const MC: &str = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
const REPORT: &str = r#"{"op":"addSheet","name":"Report"}"#;

/// The keys of a table at `at` named `name` with the columns `a` and `b`.
fn keys(name: &str, at: &str) -> String {
    format!(r#""name":"{name}","at":"{at}","columns":["a","b"]"#)
}

/// The `addTable` op of the sheet `Data`, of the table at `at`.
fn on_data(name: &str, at: &str) -> String {
    add("Data", &keys(name, at))
}

/// The refusal `reason` with the hint `hint` of the op `op` on line `line`.
fn hinted(reason: &str, op: &str, hint: &str, line: u64, pointer: &str) -> Value {
    refused(reason, op, hint, (line, pointer), &json!({}))
}

/// The workbook whose sheet `Data` has no row, and tables at `J10:K12` and
/// `M1:N3`.
fn empty() -> Vec<u8> {
    workbook(&sheet("<sheetData/>"), "")
}

#[test]
fn an_op_that_is_not_valid_is_a_fault_at_its_key() {
    let bad = add("Report", r#""name":"Sales","at":"A1","columns":["a","A"]"#);
    assert_eq!(
        found(&[CREATE, REPORT, &bad, SAVE], None),
        json!({
            "code": "op_invalid",
            "args": {"reason": "column_name_taken", "op": "addTable", "hint": "a"},
            "location": {"line": 3, "pointer": "/columns/1"},
        })
    );
}

#[test]
fn an_op_of_1019_columns_is_the_widest_the_values_of_an_op_leave_room_for() {
    let op = |columns: usize| {
        let names: Vec<String> = (0..columns).map(|n| format!("c{n}")).collect();
        let names = json!(names);
        add(
            "Report",
            &format!(r#""name":"Sales","at":"A1","columns":{names}"#),
        )
    };
    let lines = |op: &str| [CREATE, REPORT, op, SAVE].map(str::to_owned);
    let (report, _) = played(&(lines(&op(1019)).join("\n") + "\n"), None);
    assert_eq!(report["ok"], true, "{report}");
    let (report, _) = played(&(lines(&op(1020)).join("\n") + "\n"), None);
    assert_eq!(
        report["diagnostics"][0]["args"]["reason"], "values_too_many",
        "{report}"
    );
}

#[test]
fn a_sheet_that_is_missing_or_not_a_worksheet_is_refused() {
    for (name, reason) in [("Nope", "sheet_missing"), ("Chart", "not_worksheet")] {
        assert_eq!(
            found(
                &[OPEN, &add(name, &keys("Sales", "A1")), SAVE],
                Some(&empty())
            ),
            plain(reason, "addTable", 2, "/sheet")
        );
    }
}

#[test]
fn a_name_excel_does_not_take_is_refused_with_the_rule_it_breaks() {
    let long = "x".repeat(256);
    for (name, rule) in [
        ("", "character"),
        ("1st", "character"),
        ("My Table", "character"),
        (long.as_str(), "too_long"),
        ("A1", "reference"),
        ("R1C1", "reference"),
        ("true", "boolean"),
        ("_xlfn.x", "reserved_prefix"),
        ("_xlnm.Print_Area", "builtin_scope"),
    ] {
        assert_eq!(
            found(
                &[CREATE, REPORT, &add("Report", &keys(name, "A1")), SAVE],
                None
            ),
            hinted("table_name_invalid", "addTable", rule, 3, "/name"),
            "{name}"
        );
    }
}

#[test]
fn a_name_that_a_table_or_a_defined_name_of_any_scope_has_is_refused_with_that_name() {
    let names = r#"<definedNames><definedName name="Total">1</definedName><definedName name="Local" localSheetId="2">2</definedName></definedNames>"#;
    let input = workbook(&sheet("<sheetData/>"), names);
    for (name, other) in [("t2_", "T2_"), ("TOTAL", "Total"), ("local", "Local")] {
        assert_eq!(
            found(&[OPEN, &on_data(name, "A1"), SAVE], Some(&input)),
            hinted("table_name_taken", "addTable", other, 2, "/name"),
            "{name}"
        );
    }
    // The name of a table of a sheet that is deleted stays taken, when the
    // workbook had the table.
    let lines = [
        OPEN,
        r#"{"op":"deleteSheet","sheet":"Data"}"#,
        &add("Plain", &keys("T1_", "A1")),
        SAVE,
    ];
    assert_eq!(
        found(&lines, Some(&input)),
        hinted("table_name_taken", "addTable", "T1_", 3, "/name")
    );
    let lines = [
        OPEN,
        &on_data("Sales", "A1"),
        &add("Plain", &keys("SALES", "A1")),
        SAVE,
    ];
    assert_eq!(
        found(&lines, Some(&input)),
        hinted("table_name_taken", "addTable", "Sales", 3, "/name")
    );
    let lines = [
        OPEN,
        &on_data("Sales", "A1"),
        r#"{"op":"setDefinedName","name":"sales","formula":"1"}"#,
        SAVE,
    ];
    assert_eq!(
        found(&lines, Some(&input)),
        hinted("defined_name_table", "setDefinedName", "Sales", 3, "/name")
    );
}

#[test]
fn a_table_over_another_is_refused_at_the_save_at_the_later_op() {
    let lines = [OPEN, &on_data("One", "A1"), &on_data("Two", "K11"), SAVE];
    assert_eq!(
        found(&lines, Some(&empty())),
        hinted("table_overlap", "addTable", "J10:K12", 3, "/at")
    );
    for report in [
        (CREATE, REPORT, "Report"),
        (OPEN, r#"{"op":"activateSheet","sheet":"Data"}"#, "Data"),
    ] {
        let (first, second, name) = report;
        // The first table grows to the last row, over the second.
        let lines = [
            first,
            second,
            &add(name, &keys("One", "A1")),
            &add(name, &keys("Two", "B5")),
            SAVE,
        ];
        let input = (first == OPEN).then(empty);
        assert_eq!(
            found(&lines, input.as_deref()),
            hinted("table_overlap", "addTable", "A1:B5", 4, "/at")
        );
    }
}

#[test]
fn a_table_over_the_range_of_a_merge_op_is_refused_at_that_op_in_either_order() {
    let merge = |name: &str, clear: &str| {
        format!(r#"{{"op":"merge","sheet":"{name}","range":"B2:C2"{clear}}}"#)
    };
    let over = |name: &str| {
        add(
            name,
            r#""name":"Sales","at":"A1","columns":["a","b"],"lastRow":3"#,
        )
    };
    let clear = r#","clearValues":true"#;
    for (name, clear) in [("Report", ""), ("Data", ""), ("Data", clear)] {
        let (merge, table) = (merge(name, clear), over(name));
        for (lines, line) in [
            ([OPEN, REPORT, &merge, &table, SAVE], 3),
            ([OPEN, REPORT, &table, &merge, SAVE], 4),
        ] {
            assert_eq!(
                found(&lines, Some(&empty())),
                hinted("merge_table", "merge", "A1:B3", line, "/range"),
                "{name} {clear}"
            );
        }
    }
}

#[test]
fn a_table_over_a_range_or_a_filter_the_sheet_had_is_refused_at_its_op() {
    let input = workbook(
        &sheet(concat!(
            r#"<sheetData/><autoFilter ref="A20:C30"/>"#,
            r#"<mergeCells count="2"><mergeCell ref="E1:F1"/><mergeCell ref="B2:C2"/></mergeCells>"#
        )),
        "",
    );
    let lines = [OPEN, &on_data("One", "A5"), &on_data("Two", "A1"), SAVE];
    let last = |at: &str, last: u32| {
        add(
            "Data",
            &format!(r#""name":"One","at":"{at}","columns":["a","b"],"lastRow":{last}"#),
        )
    };
    assert_eq!(
        found(
            &[
                OPEN,
                &last("A5", 9),
                &last("A1", 2).replace("One", "Two"),
                SAVE
            ],
            Some(&input)
        ),
        hinted("table_merge", "addTable", "B2:C2", 3, "/at")
    );
    assert_eq!(
        found(&[OPEN, &last("C15", 20), SAVE], Some(&input)),
        hinted("auto_filter_table", "addTable", "A20:C30", 2, "/at")
    );
    // Two tables come before a merge.
    assert_eq!(
        found(&lines, Some(&input)),
        hinted("table_overlap", "addTable", "A5:B6", 3, "/at")
    );
}

#[test]
fn a_sheet_that_keeps_its_tables_filter_or_merged_ranges_in_an_alternate_content_takes_no_table() {
    for (kind, element) in [
        ("autoFilter", r#"<autoFilter ref="H1:I5"/>"#),
        (
            "mergeCells",
            r#"<mergeCells count="1"><mergeCell ref="H1:I5"/></mergeCells>"#,
        ),
        ("tableParts", r#"<tableParts count="0"/>"#),
    ] {
        for content in [
            format!(r#"<mc:Choice Requires="x">{element}</mc:Choice><mc:Fallback/>"#),
            format!(r#"<mc:Choice Requires="x"/><mc:Fallback>{element}</mc:Fallback>"#),
        ] {
            let body = sheet(&format!(
                r#"<sheetData/><mc:AlternateContent {MC} xmlns:x="urn:x">{content}</mc:AlternateContent>"#
            ));
            let input = workbook(&body, "");
            // The range is not compared: a table beside it is refused too.
            for at in ["H1", "A20"] {
                assert_eq!(
                    found(&[OPEN, &on_data("Sales", at), SAVE], Some(&input)),
                    veiled(&body, kind),
                    "{at} {content}"
                );
            }
        }
    }
}

/// The diagnostic of the sheet `Data` whose element `name` is in or around the
/// first `mc:AlternateContent` of `body`.
fn veiled(body: &str, name: &str) -> Value {
    json!({
        "code": "xml_schema_invalid",
        "args": {
            "offset": body.find("<mc:AlternateContent").unwrap(),
            "reason": "unexpected_element",
            "name": name,
        },
        "location": {"part": format!("/{DATA}")},
    })
}

/// An `mc:AlternateContent` with `choice` and `fallback`.
fn alternate(choice: &str, fallback: &str) -> String {
    format!(
        r#"<mc:AlternateContent {MC} xmlns:x="urn:x"><mc:Choice Requires="x">{choice}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#
    )
}

#[test]
fn a_sheet_with_an_alternate_content_inside_its_merged_ranges_takes_no_table() {
    let merge = r#"<mergeCell ref="H1:I5"/>"#;
    let body = sheet(&format!(
        r#"<sheetData/><mergeCells count="1">{}</mergeCells>"#,
        alternate(merge, merge)
    ));
    let lines = [OPEN, &on_data("Sales", "H1"), SAVE];
    assert_eq!(
        found(&lines, Some(&workbook(&body, ""))),
        veiled(&body, "mergeCells")
    );
}

#[test]
fn a_sheet_that_keeps_its_rows_in_an_alternate_content_takes_no_table() {
    let rows = r#"<sheetData><row r="8"><c r="H8"><v>1</v></c></row></sheetData>"#;
    let body = sheet(&alternate("", rows));
    // With a `lastRow` too: the header cells are written among the rows.
    let with_last = on_data("Sales", "H1").replace("}", r#","lastRow":9}"#);
    for op in [on_data("Sales", "H1"), with_last] {
        assert_eq!(
            found(&[OPEN, &op, SAVE], Some(&workbook(&body, ""))),
            veiled(&body, "sheetData"),
            "{op}"
        );
    }
}

#[test]
fn a_sheet_that_keeps_other_elements_in_an_alternate_content_takes_a_table() {
    // The form in which Excel writes the form controls of a sheet.
    let controls = format!(
        r#"<mc:AlternateContent {MC}><mc:Choice Requires="x14" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><controls><mc:AlternateContent><mc:Choice Requires="x14"><control shapeId="1025" name="Button 1"/></mc:Choice></mc:AlternateContent></controls></mc:Choice></mc:AlternateContent>"#
    );
    let body = |rows: &str, parts: &str| {
        sheet(&format!(
            r#"<sheetData>{rows}</sheetData><mergeCells count="1"><mergeCell ref="A20:B21"/></mergeCells>{controls}{parts}"#
        ))
    };
    let input = workbook(&body("", ""), "");
    let (_, bytes) = written(&[OPEN, &on_data("Sales", "H1"), SAVE], Some(&input));
    assert_eq!(
        zip_entry(&bytes, DATA).unwrap(),
        body(
            r#"<row r="1"><c r="H1" t="inlineStr"><is><t>a</t></is></c><c r="I1" t="inlineStr"><is><t>b</t></is></c></row>"#,
            &format!(
                r#"<tableParts count="1"><tablePart xmlns:r="{R}" r:id="rId3"/></tableParts>"#
            ),
        )
    );
}

#[test]
fn a_table_over_the_range_of_a_filter_op_is_refused_at_that_op_in_either_order() {
    for name in ["Report", "Data"] {
        let filter = format!(r#"{{"op":"autoFilter","sheet":"{name}","range":"B2:F9"}}"#);
        let table = add(name, &keys("Sales", "A1"));
        for (lines, line) in [
            ([OPEN, REPORT, &filter, &table, SAVE], 3),
            ([OPEN, REPORT, &table, &filter, SAVE], 4),
        ] {
            assert_eq!(
                found(&lines, Some(&empty())),
                hinted("auto_filter_table", "autoFilter", "A1:B2", line, "/range"),
                "{name}"
            );
        }
    }
}

#[test]
fn a_header_on_a_sheet_the_session_added_is_written_after_what_the_sheet_holds() {
    let rows = r#"{"op":"rows","sheet":"Report","rows":[{"cells":[1]},{"cells":[2]}]}"#;
    let cell =
        |at: &str, keys: &str| format!(r#"{{"op":"cell","sheet":"Report","at":"{at}",{keys}}}"#);
    let behind = |op: &str, line, last_row: u64, last_column: Option<u64>| {
        let mut extra = json!({"lastRow": last_row});
        if let Some(column) = last_column {
            extra["lastColumn"] = json!(column);
        }
        refused("cell_behind_rows", op, "", (line, "/at"), &extra)
    };
    let table = add("Report", &keys("Sales", "A2"));
    assert_eq!(
        found(&[CREATE, REPORT, rows, &table, SAVE], None),
        behind("addTable", 4, 2, None)
    );
    let beside = add("Report", &keys("Sales", "B2"));
    assert_eq!(
        found(
            &[CREATE, REPORT, &cell("B2", r#""value":1"#), &beside, SAVE],
            None
        ),
        behind("addTable", 4, 2, Some(2))
    );
    for keys in [r#""value":1"#, r#""style":"Bold""#] {
        assert_eq!(
            found(
                &[CREATE, REPORT, BOLD, &table, &cell("B2", keys), SAVE],
                None
            ),
            behind("cell", 5, 2, Some(2))
        );
    }
}

#[test]
fn a_ninth_sheet_with_a_header_is_refused_as_a_ninth_sheet_with_rows() {
    let mut lines = vec![CREATE.to_owned()];
    for number in 1..=9 {
        lines.push(format!(r#"{{"op":"addSheet","name":"S{number}"}}"#));
        lines.push(add(
            &format!("S{number}"),
            &keys(&format!("T{number}_"), "A1"),
        ));
    }
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert_eq!(
        found(&lines, None),
        refused(
            "sheets_with_rows_too_many",
            "addTable",
            "",
            (19, "/sheet"),
            &json!({"max": 8})
        )
    );
}

#[test]
fn a_header_on_rows_that_were_appended_or_replaced_is_refused_and_so_is_replacing_it() {
    let table = |at: &str| add("Ledger", &keys("Sales", at));
    let append = op("appendRows", "Ledger", r#","rows":[{"cells":[1]}]"#);
    assert_eq!(
        found(&[OPEN, &append, &table("A4"), SAVE], Some(&book())),
        refused(
            "row_in_appended_rows",
            "addTable",
            "",
            (3, "/at"),
            &json!({"row": 4, "firstRow": 4})
        )
    );
    let replace = op("replaceRows", "Ledger", r#","rows":[]"#);
    assert_eq!(
        found(&[OPEN, &replace, &table("A1"), SAVE], Some(&book())),
        plain("rows_replaced", "addTable", 3, "")
    );
    assert_eq!(
        found(&[OPEN, &table("A1"), &replace, SAVE], Some(&book())),
        plain("rows_edited", "replaceRows", 3, "")
    );
}

#[test]
fn a_later_op_that_writes_to_the_header_of_a_table_added_is_refused_with_its_range() {
    let table = add("Ledger", &keys("Sales", "B2"));
    let cell = |at: &str, keys: &str| op("cell", "Ledger", &format!(r#","at":"{at}",{keys}"#));
    let merge = |range: &str| {
        op(
            "merge",
            "Ledger",
            &format!(r#","range":"{range}","clearValues":true"#),
        )
    };
    let header = |op: &str, pointer| hinted("table_header", op, "B2:C2", 3, pointer);
    for keys in [r#""value":1"#, r#""value":null"#, r#""formula":"1""#] {
        assert_eq!(
            found(&[OPEN, &table, &cell("C2", keys), SAVE], Some(&book())),
            header("cell", "/at"),
            "{keys}"
        );
    }
    assert_eq!(
        found(&[OPEN, &table, &merge("C1:C2"), SAVE], Some(&book())),
        header("merge", "/range")
    );
    // The merge keeps the value of its top-left cell, so what refuses it is the
    // cells it shares with the table.
    assert_eq!(
        found(&[OPEN, &table, &merge("C2:D2"), SAVE], Some(&book())),
        hinted("merge_table", "merge", "B2:C3", 3, "/range")
    );
    let beside = [cell("D2", r#""value":1"#), cell("B3", r#""value":1"#)];
    written(
        &[OPEN, &table, &beside[0], &beside[1], &merge("D2:D3"), SAVE],
        Some(&book()),
    );
}

#[test]
fn a_header_cell_that_a_formula_owns_is_refused_at_the_op_of_the_table() {
    let body = r#"<sheetData><row r="1"><c r="A1"><f t="array" ref="A1:A3">D1:D3</f><v>1</v></c></row><row r="2"><c r="A2"><v>1</v></c></row></sheetData>"#;
    let input = workbook_with(&[("Data", &sheet(body))], Some(STYLES), ("", false));
    assert_eq!(
        found(&[OPEN, &on_data("Sales", "A2"), SAVE], Some(&input)),
        hinted("cell_in_formula", "addTable", "A1:A3", 2, "/at")
    );
}

#[test]
fn a_worksheet_whose_relationships_are_not_all_known_is_refused() {
    let missing = rels(&rel_of("rId1", &format!("{R}/table"), "../tables/none.xml"));
    let input = with_relationships(&missing);
    let last = |lines: &[&str]| {
        let (report, _) = played(&ops(lines), Some(&input));
        let found = report["diagnostics"].as_array().unwrap().last().cloned();
        let found = found.unwrap();
        json!({"code": found["code"], "args": found["args"], "location": found["location"]})
    };
    assert_eq!(
        last(&[OPEN, &add("Ledger", &keys("Sales", "A1")), SAVE]),
        hinted(
            "relationships_unknown",
            "addTable",
            "/xl/worksheets/_rels/sheet1.xml.rels",
            2,
            "/sheet"
        )
    );
}

/// The workbook of the sheet `Ledger`, whose Relationships part is `text`.
fn with_relationships(text: &str) -> Vec<u8> {
    let bytes = workbook_with(&[("Ledger", &part(LEDGER))], None, ("", false));
    let names = crate::support::zip_names(&bytes);
    let parts: Vec<(&str, String)> = (names.iter())
        .map(|name| {
            (
                name.as_str(),
                crate::support::zip_entry(&bytes, name).unwrap(),
            )
        })
        .collect();
    let mut entries: Vec<(&str, &str)> = (parts.iter())
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    entries.push(("xl/worksheets/_rels/sheet1.xml.rels", text));
    crate::support::zip(&entries)
}

#[test]
fn the_tables_of_a_session_are_at_most_1024_and_those_of_a_deleted_sheet_are_not_counted() {
    let table = |name: &str, number: u32| {
        let column = number / 500 * 2;
        let letter = char::from(b'A' + u8::try_from(column).unwrap());
        let (row, sheet) = (number % 500 * 2 + 1, name);
        add(
            sheet,
            &format!(
                r#""name":"{sheet}_{number}_","at":"{letter}{row}","columns":["a"],"lastRow":{}"#,
                row + 1
            ),
        )
    };
    let mut lines = vec![OPEN.to_owned(), REPORT.to_owned(), table("Report", 0)];
    lines.extend((0..1023).map(|number| table("Data", number)));
    let mut over = lines.clone();
    over.push(table("Plain", 0));
    let as_ops = |lines: &[String]| -> Value {
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        found(&lines, Some(&empty()))
    };
    assert_eq!(
        as_ops(&over),
        refused(
            "tables_too_many",
            "addTable",
            "",
            (1027, "/op"),
            &json!({"max": 1024})
        )
    );
    lines.push(r#"{"op":"deleteSheet","sheet":"Report"}"#.to_owned());
    lines.push(table("Plain", 0));
    lines.push(table("Plain", 1));
    // The 1,024th is taken once the sheet is deleted, and the next is not.
    assert_eq!(
        as_ops(&lines)["location"],
        json!({"line": 1029, "pointer": "/op"})
    );
    lines.splice(
        lines.len() - 2..lines.len() - 2,
        [r#"{"op":"deleteSheet","sheet":"Data"}"#.to_owned()],
    );
    lines.push(SAVE.to_owned());
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    written(&lines, Some(&empty()));
}

#[test]
fn the_columns_of_the_tables_of_a_session_are_at_most_16384() {
    let names = |count: usize| json!((0..count).map(|n| format!("c{n}")).collect::<Vec<_>>());
    let table = |name: &str, number: usize, count: usize| {
        let row = number * 2 + 1;
        add(
            name,
            &format!(
                r#""name":"{name}_{number}_","at":"A{row}","columns":{},"lastRow":{}"#,
                names(count),
                row + 1
            ),
        )
    };
    // 16 tables of 1,000 columns, then 384 to the most.
    let mut lines = vec![OPEN.to_owned(), REPORT.to_owned(), table("Report", 0, 1000)];
    lines.extend((0..15).map(|number| table("Plain", number, 1000)));
    let over = |lines: &[String]| {
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        found(&lines, Some(&empty()))
    };
    lines.push(table("Plain", 15, 385));
    let refusal = |line: u64| {
        refused(
            "table_columns_too_many",
            "addTable",
            "",
            (line, "/columns"),
            &json!({"max": 16384}),
        )
    };
    assert_eq!(over(&lines), refusal(19));
    lines.pop();
    lines.push(table("Plain", 15, 384));
    lines.push(table("Plain", 16, 1));
    assert_eq!(over(&lines), refusal(20));
    lines.pop();
    lines.push(r#"{"op":"deleteSheet","sheet":"Report"}"#.to_owned());
    lines.push(table("Plain", 16, 1000));
    lines.push(table("Plain", 17, 1));
    assert_eq!(over(&lines), refusal(22));
}
