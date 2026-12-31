//! The faults and the refusals of the `addTable` op end to end through the
//! public functions, and the refusals of the ops on a sheet that a table was
//! added to: for each the whole diagnostic (its code, its args, and its line
//! and pointer).

use super::existing_headers;
use super::existing_rows::{LEDGER, append, cell, clear, replace};
use super::layout::{
    DATA, OPEN, SAVE, found, found_in, invalid, on_data, refused, refused_max, run, workbook,
    workbook_of, workbook_with,
};
use super::tables::{ADD, CREATE, add, created, part};
use crate::support::{zip, zip_names};
use serde_json::{Value, json};

/// The diagnostic of the op `op` on line 3, after a sheet `Report` is added.
fn third(op: &str) -> Value {
    found_in(&[CREATE, ADD, op, SAVE], None)
}

/// The op `addTable` with the keys `keys` after its `sheet`, JSON.
fn with(keys: &str) -> String {
    format!(r#"{{"op":"addTable","sheet":"Report",{keys}}}"#)
}

#[test]
fn an_op_whose_keys_are_missing_or_of_another_type_is_not_valid() {
    let missing = [
        (r#""at":"A1","columns":["a"]"#, "name"),
        (r#""name":"T","columns":["a"]"#, "at"),
        (r#""name":"T","at":"A1""#, "columns"),
    ];
    for (keys, key) in missing {
        let expected = invalid("required", "addTable", key, 3, "");
        assert_eq!(third(&with(keys)), expected, "{keys}");
    }
    let no_sheet = r#"{"op":"addTable","name":"T","at":"A1","columns":["a"]}"#;
    let expected = invalid("required", "addTable", "sheet", 3, "");
    assert_eq!(third(no_sheet), expected);
    let types = [
        (r#""name":1,"at":"A1","columns":["a"]"#, "/name", "a string"),
        (r#""name":"T","at":null,"columns":["a"]"#, "/at", "a string"),
        (
            r#""name":"T","at":"A1","columns":"a""#,
            "/columns",
            "an array",
        ),
        (
            r#""name":"T","at":"A1","columns":null"#,
            "/columns",
            "an array",
        ),
        (
            r#""name":"T","at":"A1","columns":["a",2]"#,
            "/columns/1",
            "a string",
        ),
        (
            r#""name":"T","at":"A1","columns":["a"],"lastRow":2.0"#,
            "/lastRow",
            "an integer",
        ),
        (
            r#""name":"T","at":"A1","columns":["a"],"lastRow":null"#,
            "/lastRow",
            "an integer",
        ),
        (
            r#""name":"T","at":"A1","columns":["a"],"tableStyle":1"#,
            "/tableStyle",
            "a string or null",
        ),
        (
            r#""name":"T","at":"A1","columns":["a"],"filterButtons":null"#,
            "/filterButtons",
            "a boolean",
        ),
    ];
    for (keys, pointer, hint) in types {
        let expected = invalid("wrong_type", "addTable", hint, 3, pointer);
        assert_eq!(third(&with(keys)), expected, "{keys}");
    }
    let unknown = with(r#""name":1,"last_row":3"#);
    let expected = invalid("unknown_key", "addTable", "lastRow", 3, "/last_row");
    assert_eq!(third(&unknown), expected);
}

#[test]
fn a_value_a_table_does_not_take_is_not_valid() {
    let long = "a".repeat(256);
    // 128 characters of two UTF-16 code units each.
    let pairs = "𝄞".repeat(128);
    let length = "1 to 255 UTF-16 code units";
    let control = "no control characters";
    let of = |at: &str, columns: &[&str], more: &str| add("Report", "T", at, columns, more);
    let cases = [
        (of("A0", &["a"], ""), "not_cell_reference", "/at", ""),
        (of("$A$1", &["a"], ""), "not_cell_reference", "/at", ""),
        (of("A1:B1", &["a"], ""), "not_cell_reference", "/at", ""),
        (
            of("A1048576", &["a"], ""),
            "out_of_range",
            "/at",
            "1 to 1048575",
        ),
        (of("A1", &[], ""), "out_of_range", "/columns", "1 to 16384"),
        (of("XFD1", &[], ""), "out_of_range", "/columns", "1 to 1"),
        (
            of("XFC1", &["a", "b", "c"], ""),
            "out_of_range",
            "/columns",
            "1 to 2",
        ),
        (
            of("A1", &["a", ""], ""),
            "out_of_range",
            "/columns/1",
            length,
        ),
        (of("A1", &[&long], ""), "out_of_range", "/columns/0", length),
        (
            of("A1", &[&pairs], ""),
            "out_of_range",
            "/columns/0",
            length,
        ),
        (
            of("A1", &["a\nb"], ""),
            "out_of_range",
            "/columns/0",
            control,
        ),
        (
            of("A1", &["a\tb"], ""),
            "out_of_range",
            "/columns/0",
            control,
        ),
        (
            of("A1", &["\u{7f}"], ""),
            "out_of_range",
            "/columns/0",
            control,
        ),
        (
            of("A1", &["\u{85}"], ""),
            "out_of_range",
            "/columns/0",
            control,
        ),
        (
            of("A1", &["\u{0}"], ""),
            "out_of_range",
            "/columns/0",
            control,
        ),
        (
            of("A1", &["a\u{ffff}"], ""),
            "out_of_range",
            "/columns/0",
            control,
        ),
        (
            of("A1", &["Größe", "b", "GRÖSSE", "gRÖßE"], ""),
            "column_name_taken",
            "/columns/3",
            "Größe",
        ),
        (
            of("A7", &["a"], r#","lastRow":7"#),
            "out_of_range",
            "/lastRow",
            "8 to 1048576",
        ),
        (
            of("A7", &["a"], r#","lastRow":0"#),
            "out_of_range",
            "/lastRow",
            "8 to 1048576",
        ),
        (
            of("A7", &["a"], r#","lastRow":1048577"#),
            "out_of_range",
            "/lastRow",
            "8 to 1048576",
        ),
        (
            of("A7", &["a"], r#","lastRow":18446744073709551615"#),
            "out_of_range",
            "/lastRow",
            "8 to 1048576",
        ),
    ];
    for (op, reason, pointer, hint) in cases {
        let expected = invalid(reason, "addTable", hint, 3, pointer);
        assert_eq!(third(&op), expected, "{op}");
    }
    for style in [
        "",
        "tableStyleMedium2",
        "TableStyleMedium02",
        "TableStyleMedium+2",
        "TableStyleMedium",
        "TableStyleLight0",
        "TableStyleLight22",
        "TableStyleMedium29",
        "TableStyleDark12",
        "Mine",
    ] {
        let op = of("A1", &["a"], &format!(r#","tableStyle":"{style}""#));
        let expected = invalid("unknown_value", "addTable", "", 3, "/tableStyle");
        assert_eq!(third(&op), expected, "{op}");
    }
}

#[test]
fn the_values_at_the_limits_of_a_table_are_taken() {
    let long = "a".repeat(255);
    let pairs = format!("{}a", "𝄞".repeat(127));
    for (at, columns, more) in [
        ("A1048575", vec!["a"], ""),
        ("XFC1", vec!["a", "b"], r#","lastRow":1048576"#),
        (
            "A7",
            vec![&*long, &*pairs],
            r#","lastRow":8,"tableStyle":"TableStyleLight21""#,
        ),
        (
            "A1",
            vec!["a", " a", "\u{a0}"],
            r#","tableStyle":"TableStyleMedium28""#,
        ),
        ("A1", vec!["a"], r#","tableStyle":"TableStyleLight1""#),
    ] {
        created(&[&add("Report", "T", at, &columns, more)]);
    }
    // An op holds at most 1,024 values: its own keys and the names.
    let columns: Vec<String> = (0..1_021).map(|n| n.to_string()).collect();
    let columns: Vec<&str> = columns.iter().map(String::as_str).collect();
    created(&[&add("Report", "T", "A1", &columns[..1_019], "")]);
    let op = add("Report", "T", "A1", &columns, "");
    assert_eq!(third(&op)["args"]["reason"], "values_too_many");
}

#[test]
fn a_name_a_table_cannot_have_is_refused() {
    let named = |name: &str| add("Report", name, "A1", &["a"], "");
    for (name, hint) in [
        ("", "character"),
        ("a b", "character"),
        ("A1", "reference"),
        ("R1C1", "reference"),
        ("true", "boolean"),
        ("_xlnm.Print_Area", "builtin_scope"),
        ("_xlnm.Mine", "reserved_prefix"),
        (&"a".repeat(256), "too_long"),
    ] {
        let expected = refused("table_name_invalid", "addTable", hint, 3, "/name");
        assert_eq!(third(&named(name)), expected, "{name}");
    }
    let set =
        |scope: &str| format!(r#"{{"op":"setDefinedName","name":"Sales"{scope},"formula":"1"}}"#);
    let taken = |hint: &str, line| refused("table_name_taken", "addTable", hint, line, "/name");
    let after = |first: &str| {
        found_in(
            &[
                CREATE,
                ADD,
                first,
                &add("Report", "SALES", "D1", &["a"], ""),
                SAVE,
            ],
            None,
        )
    };
    assert_eq!(after(&named("Sales")), taken("Sales", 4));
    assert_eq!(after(&set("")), taken("Sales", 4));
    assert_eq!(after(&set(r#","scope":"Report""#)), taken("Sales", 4));
    // The names of the tables of the workbook, also when their sheet is
    // deleted.
    let items = add("Plain", "iTEMS", "A1", &["a"], "");
    assert_eq!(found(&[OPEN, &items, SAVE]), taken("Items", 2));
    let delete = r#"{"op":"deleteSheet","sheet":"Data"}"#;
    assert_eq!(found(&[OPEN, delete, &items, SAVE]), taken("Items", 3));
    // A defined name after the table.
    let expected = refused("defined_name_table", "setDefinedName", "Sales", 4, "/name");
    let lines = [CREATE, ADD, &named("Sales"), &set(""), SAVE];
    assert_eq!(found_in(&lines, None), expected);
}

#[test]
fn a_table_that_overlaps_another_is_refused_at_the_later_op_at_the_save() {
    let table = |name: &str, at: &str, more: &str| add("Report", name, at, &["a", "b"], more);
    let rows = r#"{"op":"rows","sheet":"Report","rows":[{"row":9,"cells":[1]}]}"#;
    let expected = refused("table_overlap", "addTable", "A1:B9", 4, "/at");
    let lines = [
        CREATE,
        ADD,
        &table("T", "A1", ""),
        &table("U", "B9", ""),
        SAVE,
    ];
    // The row 9 of the second header is what the first table grows to.
    assert_eq!(found_in(&lines, None), expected);
    let lines = [
        CREATE,
        ADD,
        &table("T", "A1", ""),
        &table("U", "C1", ""),
        rows,
        SAVE,
    ];
    assert_eq!(run(&lines, None).0["ok"], true);
    // With a table of the workbook, `J10:K12`.
    let of = |at: &str, more: &str| add("Data", "T", at, &["a"], more);
    let expected = refused("table_overlap", "addTable", "J10:K12", 2, "/at");
    for (at, more) in [("J11", r#","lastRow":20"#), ("K9", ""), ("J10", "")] {
        assert_eq!(found(&[OPEN, &of(at, more), SAVE]), expected, "{at}");
    }
    for (at, more) in [
        ("J8", r#","lastRow":9"#),
        ("J13", ""),
        ("I10", ""),
        ("L10", ""),
    ] {
        let (report, _) = run(&[OPEN, &of(at, more), SAVE], Some(&workbook()));
        assert_eq!(report["ok"], true, "{at}: {report}");
    }
    // The ranges are compared at the save, so a fault of a later op is
    // reported before.
    let later = r#"{"op":"merge","sheet":"Nope","range":"A1:B2"}"#;
    let expected = refused("sheet_missing", "merge", "", 3, "/sheet");
    assert_eq!(found(&[OPEN, &of("J10", ""), later, SAVE]), expected);
}

#[test]
fn a_merged_range_that_overlaps_a_table_added_is_refused_at_its_op_or_at_the_table() {
    // On a sheet added, whichever op comes first.
    let table = add("Report", "T", "A1", &["a", "b"], r#","lastRow":5"#);
    let merge = |range: &str| format!(r#"{{"op":"merge","sheet":"Report","range":"{range}"}}"#);
    let (over, off) = (merge("B5:C5"), merge("C1:D4"));
    let at = |line| refused("merge_table", "merge", "A1:B5", line, "/range");
    assert_eq!(
        found_in(&[CREATE, ADD, &off, &over, &table, SAVE], None),
        at(4)
    );
    assert_eq!(
        found_in(&[CREATE, ADD, &table, &off, &over, SAVE], None),
        at(5)
    );
    created(&[&table, &off]);
    // On a worksheet the workbook had: the op's ranges, then the part's
    // `A1:B1` and `D1:E2`.
    let table = |at: &str| {
        on_data(
            "addTable",
            &format!(r#","name":"T","at":"{at}","columns":["a"]"#),
        )
    };
    let merge = |range: &str, more: &str| on_data("merge", &format!(r#","range":"{range}"{more}"#));
    let clearing = r#","clearValues":true"#;
    for more in ["", clearing] {
        let lines = [OPEN, &merge("G2:H2", more), &table("G1"), SAVE];
        let expected = refused("merge_table", "merge", "G1:G2", 2, "/range");
        assert_eq!(found(&lines), expected, "{more}");
    }
    let expected = refused("table_merge", "addTable", "D1:E2", 2, "/at");
    assert_eq!(found(&[OPEN, &table("E1"), SAVE]), expected);
    // A range of the part that an op removed and merged again is the op's.
    let unmerge = on_data("unmerge", r#","range":"D1:E2""#);
    let lines = [OPEN, &unmerge, &merge("D1:E2", ""), &table("E1"), SAVE];
    let expected = refused("merge_table", "merge", "E1:E2", 3, "/range");
    assert_eq!(found(&lines), expected);
    let lines = [OPEN, &unmerge, &table("E1"), SAVE];
    assert_eq!(run(&lines, Some(&workbook())).0["ok"], true);
    // A range merged with `clearValues`, removed and merged again without it is
    // refused at the line of the second `merge`.
    let lines = [
        OPEN,
        &merge("G2:H2", clearing),
        &on_data("unmerge", r#","range":"G2:H2""#),
        &merge("G2:H2", ""),
        &table("G1"),
        SAVE,
    ];
    let expected = refused("merge_table", "merge", "G1:G2", 4, "/range");
    assert_eq!(found(&lines), expected);
}

#[test]
fn an_overlap_with_a_table_added_is_reported_after_the_overlaps_of_merged_ranges() {
    let merge = |sheet: &str, range: &str| {
        format!(r#"{{"op":"merge","sheet":"{sheet}","range":"{range}"}}"#)
    };
    // The table at `G1`, and two merged ranges that overlap before a third that
    // overlaps the table.
    let on = |sheet: &str| {
        let ranges = ["M4:N4", "M4:O5", "G1:H1"].map(|range| merge(sheet, range));
        (add(sheet, "T", "G1", &["a", "b"], ""), ranges)
    };
    let (table, [one, two, three]) = on("Report");
    let expected = refused("merge_overlap", "merge", "M4:N4", 5, "/range");
    let lines = [CREATE, ADD, &table, &one, &two, &three, SAVE];
    assert_eq!(found_in(&lines, None), expected);
    let (table, [one, two, three]) = on("Data");
    let expected = refused("merge_overlap", "merge", "M4:N4", 4, "/range");
    let lines = [OPEN, &table, &one, &two, &three, SAVE];
    assert_eq!(found(&lines), expected);
    // A table the workbook had, `J10:K12`, is before both.
    let lines = [
        OPEN,
        &table,
        &one,
        &two,
        &three,
        &merge("Data", "K12:L12"),
        SAVE,
    ];
    let expected = refused("merge_table", "merge", "J10:K12", 6, "/range");
    assert_eq!(found(&lines), expected);
}

#[test]
fn a_merge_that_clears_values_and_overlaps_a_table_added_is_refused_at_the_save() {
    let table = add("Data", "T", "G1", &["a"], "");
    // `G1`, the cell of the header, is the one that the merge keeps.
    let merge = on_data("merge", r#","range":"G1:G2","clearValues":true"#);
    let expected = refused("merge_table", "merge", "G1:G2", 3, "/range");
    assert_eq!(found(&[OPEN, &table, &merge, SAVE]), expected);
    // The fault of a later op is therefore reported before it.
    let later = r#"{"op":"merge","sheet":"Nope","range":"A1:B2"}"#;
    let expected = refused("sheet_missing", "merge", "", 4, "/sheet");
    assert_eq!(found(&[OPEN, &table, &merge, later, SAVE]), expected);
}

#[test]
fn an_auto_filter_that_overlaps_a_table_added_is_refused_at_its_op_or_at_the_table() {
    let filter = |sheet: &str, range: &str| {
        format!(r#"{{"op":"autoFilter","sheet":"{sheet}","range":{range}}}"#)
    };
    let table = add("Report", "T", "A1", &["a"], "");
    let over = filter("Report", r#""A2:B4""#);
    let at = |line| refused("auto_filter_table", "autoFilter", "A1:A2", line, "/range");
    assert_eq!(found_in(&[CREATE, ADD, &over, &table, SAVE], None), at(3));
    assert_eq!(found_in(&[CREATE, ADD, &table, &over, SAVE], None), at(4));
    created(&[&table, &over, &filter("Report", "null")]);
    // The filter `B2:C4` of the part, which a later op removes or moves.
    let input = workbook_with(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/><autoFilter ref="B2:C4"/></worksheet>"#,
    );
    let table = add("Plain", "T", "C1", &["a"], "");
    let expected = refused("auto_filter_table", "addTable", "B2:C4", 2, "/at");
    assert_eq!(found_in(&[OPEN, &table, SAVE], Some(&input)), expected);
    for range in ["null", r#""A5:B6""#] {
        let (report, _) = run(&[OPEN, &table, &filter("Plain", range), SAVE], Some(&input));
        assert_eq!(report["ok"], true, "{range}: {report}");
    }
    let expected = refused("auto_filter_table", "autoFilter", "C1:C2", 3, "/range");
    let lines = [OPEN, &table, &filter("Plain", r#""C1:D1""#), SAVE];
    assert_eq!(found_in(&lines, Some(&input)), expected);
}

#[test]
fn the_overlaps_of_a_sheet_are_reported_in_the_order_tables_merges_filter() {
    let sheets = |sheet: &str, first: &str, input: Option<&[u8]>, line: u64| {
        let merge = format!(r#"{{"op":"merge","sheet":"{sheet}","range":"F1:G1"}}"#);
        let filter = format!(r#"{{"op":"autoFilter","sheet":"{sheet}","range":"F1:G2"}}"#);
        let (one, two) = (
            add(sheet, "T", "F1", &["a", "b"], ""),
            add(sheet, "U", "G2", &["a"], ""),
        );
        let mut lines = vec![first, &filter, &merge, &one, &two, SAVE];
        if input.is_none() {
            lines.insert(1, ADD);
        }
        let expected = refused("table_overlap", "addTable", "F1:G2", line + 3, "/at");
        assert_eq!(found_in(&lines, input), expected);
        lines.remove(lines.len() - 2);
        let expected = refused("merge_table", "merge", "F1:G2", line + 1, "/range");
        assert_eq!(found_in(&lines, input), expected);
        lines.remove(lines.len() - 3);
        let expected = refused("auto_filter_table", "autoFilter", "F1:G2", line, "/range");
        assert_eq!(found_in(&lines, input), expected);
    };
    sheets("Report", CREATE, None, 3);
    sheets("Data", OPEN, Some(&workbook()), 2);
}

#[test]
fn a_header_that_is_not_after_the_cells_of_a_sheet_added_is_refused() {
    let table = add("Report", "T", "B2", &["a", "b"], "");
    let behind = |op: &str, line: u64, last_column: Option<u64>| {
        let mut args = json!({"reason": "cell_behind_rows", "op": op, "hint": "", "lastRow": 2});
        if let Some(column) = last_column {
            args["lastColumn"] = json!(column);
        }
        json!({"code": "op_refused", "args": args, "location": {"line": line, "pointer": "/at"}})
    };
    let rows = r#"{"op":"rows","sheet":"Report","rows":[{"row":2,"cells":[1]}]}"#;
    assert_eq!(
        found_in(&[CREATE, ADD, rows, &table, SAVE], None),
        behind("addTable", 4, None)
    );
    let at =
        |at: &str, keys: &str| format!(r#"{{"op":"cell","sheet":"Report","at":"{at}",{keys}}}"#);
    let lines = [CREATE, ADD, &at("B2", r#""value":1"#), &table, SAVE];
    assert_eq!(found_in(&lines, None), behind("addTable", 4, Some(2)));
    // A later cell of the header, also of a format alone.
    let style = r#"{"op":"style","name":"Bold","font":{"bold":true}}"#;
    for keys in [r#""value":1"#, r#""style":"Bold""#] {
        let lines = [CREATE, ADD, style, &table, &at("C2", keys), SAVE];
        assert_eq!(found_in(&lines, None), behind("cell", 5, Some(3)));
    }
    created(&[&at("A2", r#""value":1"#), &table, &at("D2", r#""value":1"#)]);
}

#[test]
fn a_header_on_a_ninth_sheet_with_rows_is_refused() {
    let names: Vec<String> = (1..=9).map(|n| format!("S{n}")).collect();
    let mut ops = vec![CREATE.to_owned()];
    ops.extend(
        names
            .iter()
            .map(|n| format!(r#"{{"op":"addSheet","name":"{n}"}}"#)),
    );
    ops.extend(
        names
            .iter()
            .map(|n| add(n, &format!("T_{n}"), "A1", &["a"], "")),
    );
    let lines: Vec<&str> = ops.iter().map(String::as_str).collect();
    let expected = refused_max("sheets_with_rows_too_many", "addTable", 19, "/sheet", 8);
    assert_eq!(found_in(&lines, None), expected);
}

#[test]
fn a_sheet_that_is_missing_or_no_worksheet_is_refused() {
    let on = |sheet: &str| add(sheet, "T", "A1", &["a"], "");
    let expected = refused("sheet_missing", "addTable", "", 2, "/sheet");
    assert_eq!(found(&[OPEN, &on("Nope"), SAVE]), expected);
    let expected = refused("not_worksheet", "addTable", "", 2, "/sheet");
    assert_eq!(found(&[OPEN, &on("Chart"), SAVE]), expected);
}

/// The sheet `Ledger` of the workbook of [`existing_headers::workbook`].
fn ledger(keys: &str) -> String {
    format!(r#"{{"op":"addTable","sheet":"Ledger","name":"Sales",{keys}}}"#)
}

#[test]
fn a_header_in_rows_that_were_appended_or_replaced_is_refused() {
    let input = existing_headers::workbook(LEDGER, &[], &[]);
    let table = ledger(r#""at":"A9","columns":["a"]"#);
    let expected = refused("rows_replaced", "addTable", "", 3, "");
    let lines = [OPEN, &replace(r#"[{"cells":[1]}]"#), &table, SAVE];
    assert_eq!(found_in(&lines, Some(&input)), expected);
    let lines = [OPEN, &append(r#"[{"row":9,"cells":[1]}]"#), &table, SAVE];
    let expected = json!({
        "code": "op_refused",
        "args": {"reason": "row_in_appended_rows", "op": "addTable", "hint": "", "row": 9, "firstRow": 9},
        "location": {"line": 3, "pointer": "/at"},
    });
    assert_eq!(found_in(&lines, Some(&input)), expected);
    // The header is a value of the rows, which `replaceRows` would drop.
    let lines = [OPEN, &table, &replace(r#"[{"cells":[1]}]"#), SAVE];
    let expected = refused("rows_edited", "replaceRows", "", 3, "");
    assert_eq!(found_in(&lines, Some(&input)), expected);
}

#[test]
fn a_value_for_a_header_cell_of_a_table_added_is_refused() {
    let input = existing_headers::workbook(LEDGER, &[], &[]);
    let table = ledger(r#""at":"F2","columns":["a","b","c"],"lastRow":9"#);
    let header = |op: &str, pointer: &str| refused("table_header", op, "F2:H2", 3, pointer);
    for at in ["F2", "G2", "H2"] {
        let lines = [OPEN, &table, &cell(at, r#","value":null"#), SAVE];
        assert_eq!(
            found_in(&lines, Some(&input)),
            header("cell", "/at"),
            "{at}"
        );
    }
    for range in [
        "G2:G3", "F2:F3", "F2:G2", "F2:H2", "G2:H2", "E2:F2", "H1:H2", "E1:I3", "G1:G2",
    ] {
        let lines = [OPEN, &table, &clear(range), SAVE];
        let expected = match range {
            // The cell the merge keeps is the only one of the header.
            "G2:G3" | "F2:F3" => refused("merge_table", "merge", "F2:H9", 3, "/range"),
            _ => header("merge", "/range"),
        };
        assert_eq!(found_in(&lines, Some(&input)), expected, "{range}");
    }
    // Cells and ranges next to the header.
    let mut lines = vec![OPEN.to_owned(), table];
    lines.extend(["E2", "I2", "F1", "F3"].map(|at| cell(at, r#","value":1"#)));
    lines.extend(["F1:H1", "D2:E2", "I2:J2"].map(clear));
    lines.push(SAVE.to_owned());
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let (report, _) = run(&lines, Some(&input));
    assert_eq!(report["ok"], true, "{report}");
}

#[test]
fn a_header_cell_that_a_formula_owns_is_refused_at_the_op_of_the_table() {
    let body = r#"<sheetData><row r="1"><c r="E1"><f t="array" ref="E1:E5">A1:A5</f><v>1</v></c></row></sheetData>"#;
    let input = existing_headers::workbook(body, &[], &[]);
    let table = ledger(r#""at":"D3","columns":["a","b"]"#);
    let expected = refused("cell_in_formula", "addTable", "E1:E5", 2, "/at");
    assert_eq!(found_in(&[OPEN, &table, SAVE], Some(&input)), expected);
}

#[test]
fn a_table_added_refreshes_the_pivot_caches_of_its_sheet() {
    let cache = concat!(
        r#"<pivotCacheDefinition xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" invalid="1">"#,
        r#"<cacheSource type="worksheet"><worksheetSource ref="A1:A1" sheet="Ledger"/></cacheSource>"#,
        r#"<cacheFields count="0"/></pivotCacheDefinition>"#,
    );
    let input = existing_headers::workbook(LEDGER, &[], &[cache]);
    let table = ledger(r#""at":"F1","columns":["a"]"#);
    let (report, bytes) = run(&[OPEN, &table, SAVE], Some(&input));
    assert_eq!(report["ok"], true, "{report}");
    let cache = part(&bytes.unwrap(), "xl/pivotCache/pivotCacheDefinition1.xml");
    assert!(cache.contains(r#"refreshOnLoad="1""#), "{cache}");
}

/// The workbook of the other tests with `edit` made to the text of the part
/// `name`.
fn edited(name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    let input = workbook();
    let names = zip_names(&input);
    let parts: Vec<(&str, String)> = names
        .iter()
        .map(|at| {
            let text = part(&input, at);
            (at.as_str(), if at == name { edit(&text) } else { text })
        })
        .collect();
    let parts: Vec<(&str, &str)> = parts.iter().map(|(name, xml)| (*name, &**xml)).collect();
    zip(&parts)
}

#[test]
fn a_worksheet_whose_relationships_were_not_all_read_takes_no_table() {
    let rels = "xl/worksheets/_rels/sheet1.xml.rels";
    let input = edited(rels, |text| {
        let more = r#"<Relationship Id="rId9" Type="x" Target="missing.xml"/></Relationships>"#;
        text.replace("</Relationships>", more)
    });
    let table = add("Data", "T", "G1", &["a"], "");
    let (report, bytes) = run(&[OPEN, &table, SAVE], Some(&input));
    assert_eq!((&report["ok"], bytes), (&json!(false), None));
    assert_eq!(report["error"], Value::Null);
    let last = report["diagnostics"].as_array().unwrap().last().unwrap();
    let last = json!({"code": last["code"], "args": last["args"], "location": last["location"]});
    let hint = "/xl/worksheets/_rels/sheet1.xml.rels";
    let expected = refused("relationships_unknown", "addTable", hint, 2, "/sheet");
    assert_eq!(last, expected);
}

#[test]
fn a_worksheet_whose_table_parts_are_a_choice_of_content_takes_no_table() {
    let wrapped = concat!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
        r#"<mc:Fallback><tableParts count="0"/></mc:Fallback></mc:AlternateContent></worksheet>"#,
    );
    let input = edited("xl/worksheets/sheet1.xml", |_| {
        DATA.replace("</worksheet>", wrapped)
    });
    let table = add("Data", "T", "G1", &["a"], "");
    let (report, bytes) = run(&[OPEN, &table, SAVE], Some(&input));
    assert_eq!((&report["ok"], bytes), (&json!(false), None));
    assert_eq!(report["error"], Value::Null, "{report}");
    let found = &report["diagnostics"][0];
    assert_eq!(found["code"], "xml_schema_invalid");
    assert_eq!(found["args"]["reason"], "unexpected_element", "{found}");
}

#[test]
fn a_table_name_the_workbook_writes_with_a_character_reference_is_a_hint_as_it_reads() {
    let input = workbook_of("Plain", "It&#101;ms", super::layout::PLAIN);
    let table = add("Plain", "Items", "A1", &["a"], "");
    let expected = refused("table_name_taken", "addTable", "Items", 2, "/name");
    assert_eq!(found_in(&[OPEN, &table, SAVE], Some(&input)), expected);
}
