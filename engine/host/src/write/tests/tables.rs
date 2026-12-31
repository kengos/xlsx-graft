//! The `addTable` op end to end through the public functions, on a sheet the
//! session added and on a worksheet the workbook had: the whole worksheet, the
//! whole table part and the whole Relationships part written.

use super::existing_cells;
use super::layout::{
    DATA, MODIFIED, OPEN, SAVE, data, found_in, on_data, refused_max, result, run, workbook,
    written,
};
use crate::support::{zip, zip_entry, zip_names};
use serde_json::json;
use xlsx_graft_cell::CellRef;

pub(super) const CREATE: &str = r#"{"op":"create"}"#;
pub(super) const ADD: &str = r#"{"op":"addSheet","name":"Report"}"#;
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// The parts of a session that creates a workbook with the sheet `Report`
/// (`sheet2.xml`: the built-in sheet that `addSheet` replaces was
/// `sheet1.xml`), runs `ops` and saves with no finding.
pub(super) fn created(ops: &[&str]) -> Vec<u8> {
    let (report, bytes) = run(&[&[CREATE, ADD], ops, &[SAVE]].concat(), None);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["diagnostics"], json!([]));
    bytes.unwrap()
}

/// The part `name` of the workbook `bytes`.
pub(super) fn part(bytes: &[u8], name: &str) -> String {
    zip_entry(bytes, name).unwrap_or_else(|| panic!("no part {name}"))
}

/// The part of a table with the filter buttons and the default style: the
/// `columns` are its names, from the left.
pub(super) fn table(id: u32, name: &str, range: &str, columns: &[&str]) -> String {
    let count = columns.len();
    let columns: String = (1..)
        .zip(columns)
        .map(|(id, name)| format!(r#"<tableColumn id="{id}" name="{name}"/>"#))
        .collect();
    format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
            r#"<table xmlns="{main}" id="{id}" name="{name}" displayName="{name}" ref="{range}" totalsRowShown="0">"#,
            r#"<autoFilter ref="{range}"/><tableColumns count="{count}">{columns}</tableColumns>"#,
            r#"<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>"#,
        ),
        main = MAIN,
        id = id,
        name = name,
        range = range,
        count = count,
        columns = columns,
    )
}

/// A cell of a string, as the rows of a sheet hold it.
fn text(at: &str, value: &str) -> String {
    format!(r#"<c r="{at}" t="inlineStr"><is><t>{value}</t></is></c>"#)
}

/// The Relationships part of a worksheet whose tables are the parts
/// `table<N>.xml` of `numbers`, `rId1` the first.
pub(super) fn table_rels(numbers: &[u32]) -> String {
    let each: String = (1..)
        .zip(numbers)
        .map(|(id, number)| {
            format!(
                r#"<Relationship Id="rId{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/table" Target="../tables/table{number}.xml"/>"#
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{each}</Relationships>"
    )
}

#[test]
fn a_table_on_a_sheet_added_holds_the_rows_after_its_header() {
    let bytes = created(&[
        r#"{"op":"addTable","sheet":"Report","name":"Sales","at":"A1","columns":["Item","Amount"]}"#,
        r#"{"op":"rows","sheet":"Report","rows":[{"cells":["a",1]},{"cells":["b",2]}]}"#,
    ]);
    let (item, amount) = (text("A1", "Item"), text("B1", "Amount"));
    let (a, b) = (text("A2", "a"), text("A3", "b"));
    assert_eq!(
        part(&bytes, "xl/worksheets/sheet2.xml"),
        format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
                r#"<worksheet xmlns="{}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
                r#"<dimension ref="A1:B3"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/>"#,
                r#"<sheetData><row r="1">{}{}</row><row r="2">{}<c r="B2"><v>1</v></c></row><row r="3">{}<c r="B3"><v>2</v></c></row></sheetData>"#,
                r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts></worksheet>"#,
            ),
            MAIN, item, amount, a, b,
        )
    );
    assert_eq!(
        part(&bytes, "xl/tables/table1.xml"),
        table(1, "Sales", "A1:B3", &["Item", "Amount"])
    );
    assert_eq!(
        part(&bytes, "xl/worksheets/_rels/sheet2.xml.rels"),
        table_rels(&[1])
    );
}

/// The op `addTable` for `sheet` with the name `name`, the header cell `at`
/// and one column for each of `columns`, and the JSON of more keys `more`
/// (each after a comma).
pub(super) fn add(sheet: &str, name: &str, at: &str, columns: &[&str], more: &str) -> String {
    format!(
        r#"{{"op":"addTable","sheet":"{sheet}","name":"{name}","at":"{at}","columns":{}{more}}}"#,
        json!(columns)
    )
}

/// The `ref` of the table part `table<number>.xml`, which holds it twice when
/// the header has filter buttons.
fn range(bytes: &[u8], number: u32) -> String {
    let table = part(bytes, &format!("xl/tables/table{number}.xml"));
    let (_, rest) = table.split_once("ref=\"").unwrap();
    rest.split_once('"').unwrap().0.to_owned()
}

#[test]
fn a_table_ends_at_its_last_row_or_at_the_last_row_of_the_sheet_at_the_save() {
    let sales = |more: &str| add("Report", "Sales", "B2", &["Item"], more);
    let rows = |rows: &str| format!(r#"{{"op":"rows","sheet":"Report","rows":[{rows}]}}"#);
    let one = rows(r#"{"cells":["a"]}"#);
    let cases: [(&[&str], &str); 9] = [
        // With no row after the header, the row after it.
        (&[&sales("")], "B2:B3"),
        (&[&sales(""), &one], "B2:B3"),
        (&[&sales(""), &one, &one], "B2:B4"),
        // A row that has a height and no cell counts, one with neither does
        // not.
        (
            &[&sales(""), &rows(r#"{"row":9,"height":20,"cells":[]}"#)],
            "B2:B9",
        ),
        (
            &[&sales(""), &one, &rows(r#"{"row":9,"cells":[]}"#)],
            "B2:B3",
        ),
        // A cell to the right of the table counts too.
        (
            &[
                &sales(""),
                r#"{"op":"cell","sheet":"Report","at":"Z7","value":1}"#,
            ],
            "B2:B7",
        ),
        // A `lastRow` stays as it is, above the last row and below it.
        (&[&sales(r#","lastRow":3"#), &one, &one, &one], "B2:B3"),
        (&[&sales(r#","lastRow":6"#), &one], "B2:B6"),
        (&[&sales(r#","lastRow":1048576"#)], "B2:B1048576"),
    ];
    for (ops, expected) in cases {
        assert_eq!(range(&created(ops), 1), expected, "{ops:?}");
    }
}

#[test]
fn the_style_the_buttons_and_the_escapes_of_a_table_are_written_as_the_op_gives_them() {
    let columns = ["A&B", "_x000A_", "<\\\"é"];
    let columns = columns.map(|name| name.replace("\\\"", "\""));
    let columns: Vec<&str> = columns.iter().map(String::as_str).collect();
    let more = r#","tableStyle":"TableStyleDark11","filterButtons":false"#;
    let plain = add("Report", "Plain", "E1", &["x"], r#","tableStyle":null"#);
    let bytes = created(&[&add("Report", "Größe", "A1", &columns, more), &plain]);
    assert_eq!(
        part(&bytes, "xl/tables/table1.xml"),
        format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
                r#"<table xmlns="{}" id="1" name="Größe" displayName="Größe" ref="A1:C2" totalsRowShown="0">"#,
                r#"<tableColumns count="3"><tableColumn id="1" name="A&amp;B"/><tableColumn id="2" name="_x005F_x000A_"/><tableColumn id="3" name="&lt;&quot;é"/></tableColumns>"#,
                r#"<tableStyleInfo name="TableStyleDark11" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>"#,
            ),
            MAIN
        )
    );
    let second = table(2, "Plain", "E1:E2", &["x"]);
    let (before, _) = second.split_once("<tableStyleInfo").unwrap();
    assert_eq!(
        part(&bytes, "xl/tables/table2.xml"),
        format!("{before}</table>")
    );
    let sheet = part(&bytes, "xl/worksheets/sheet2.xml");
    let (_, rows) = sheet.split_once("<sheetData>").unwrap();
    let cells = [
        text("A1", "A&amp;B"),
        text("B1", "_x005F_x000A_"),
        text("C1", "&lt;\"é"),
        text("E1", "x"),
    ]
    .concat();
    assert_eq!(
        rows,
        format!(
            r#"<row r="1">{cells}</row></sheetData><tableParts count="2"><tablePart r:id="rId1"/><tablePart r:id="rId2"/></tableParts></worksheet>"#
        )
    );
}

#[test]
fn the_tables_of_two_sheets_are_numbered_in_the_order_of_the_ops() {
    let other = r#"{"op":"addSheet","name":"A"}"#;
    let bytes = created(&[
        &add("Report", "First", "A1", &["a"], ""),
        other,
        &add("A", "Second", "A1", &["b"], ""),
        r#"{"op":"renameSheet","sheet":"Report","name":"Z"}"#,
        &add("z", "Third", "C1", &["c"], ""),
    ]);
    for (number, name, range, column) in [
        (1, "First", "A1:A2", "a"),
        (2, "Second", "A1:A2", "b"),
        (3, "Third", "C1:C2", "c"),
    ] {
        assert_eq!(
            part(&bytes, &format!("xl/tables/table{number}.xml")),
            table(number, name, range, &[column])
        );
    }
    let rels = |sheet: u32| {
        part(
            &bytes,
            &format!("xl/worksheets/_rels/sheet{sheet}.xml.rels"),
        )
    };
    assert_eq!([rels(2), rels(3)], [table_rels(&[1, 3]), table_rels(&[2])]);
}

#[test]
fn the_tables_of_a_deleted_sheet_are_gone_and_their_names_are_free() {
    let bytes = created(&[
        r#"{"op":"addSheet","name":"Gone"}"#,
        &add("Gone", "Sales", "A1", &["a"], ""),
        r#"{"op":"deleteSheet","sheet":"Gone"}"#,
        &add("Report", "sales", "A1", &["b"], ""),
    ]);
    assert_eq!(
        part(&bytes, "xl/tables/table1.xml"),
        table(1, "sales", "A1:A2", &["b"])
    );
    let tables = zip_names(&bytes);
    let tables = tables.iter().filter(|name| name.contains("tables/"));
    assert_eq!(tables.collect::<Vec<_>>(), ["xl/tables/table1.xml"]);
}

#[test]
fn the_table_added_to_a_worksheet_the_workbook_had_is_gone_with_the_sheet_and_its_name_is_free() {
    let (report, bytes) = written(&[
        OPEN,
        &add("Plain", "Sales", "A1", &["a", "b"], ""),
        r#"{"op":"deleteSheet","sheet":"Plain"}"#,
        &add("Data", "Sales", "G1", &["c"], ""),
        SAVE,
    ]);
    assert_eq!(report, result(&["Data", "Chart"]));
    // `sheet3.xml` was the part of `Plain`, and `table1.xml` is the table that
    // `Data` had.
    let mut names = zip_names(&bytes);
    names.sort();
    assert_eq!(
        names,
        [
            "[Content_Types].xml",
            "_rels/.rels",
            "xl/_rels/workbook.xml.rels",
            "xl/chartsheets/sheet2.xml",
            "xl/tables/table1.xml",
            "xl/tables/table2.xml",
            "xl/workbook.xml",
            "xl/worksheets/_rels/sheet1.xml.rels",
            "xl/worksheets/sheet1.xml",
        ]
    );
    assert_eq!(
        part(&bytes, "xl/tables/table2.xml"),
        table(2, "Sales", "G1:G2", &["c"])
    );
}

#[test]
fn a_table_on_a_worksheet_the_workbook_had_writes_its_header_and_joins_the_tables_there() {
    let table_op = on_data(
        "addTable",
        r#","name":"Sales","at":"A2","columns":["x","y"],"lastRow":4"#,
    );
    let (report, bytes) = written(&[OPEN, &table_op, MODIFIED]);
    assert_eq!(report, result(&["Data", "Chart", "Plain"]));
    let mut expected = DATA
        .replace(
            r#"<c r="A2"><v>2</v></c>"#,
            &(text("A2", "x") + &text("B2", "y")),
        )
        .replace(
            "</worksheet>",
            r#"<tableParts count="1"><tablePart xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId2"/></tableParts></worksheet>"#,
        );
    assert_eq!(data(&bytes), expected);
    // `table1.xml` and the `id` 1 are those of the table the sheet had.
    assert_eq!(
        part(&bytes, "xl/tables/table2.xml"),
        table(2, "Sales", "A2:B4", &["x", "y"])
    );
    // The op writes values, so the workbook asks to be calculated.
    let book = part(&bytes, "xl/workbook.xml");
    assert!(book.contains(r#"fullCalcOnLoad="1""#), "{book}");

    // The `tableParts` the sheet has gets one more.
    let had = r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts></worksheet>"#;
    let root =
        r#"main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#;
    let with_parts = |sheet: &str| {
        let sheet = sheet.replacen(r#"main">"#, root, 1);
        sheet.replace("</worksheet>", had)
    };
    let input = with_data(&with_parts(DATA));
    let (report, bytes) = run(&[OPEN, &table_op, MODIFIED], Some(&input));
    assert_eq!(report, result(&["Data", "Chart", "Plain"]));
    let (before, _) = expected.split_once("<tableParts").unwrap();
    expected = with_parts(&format!("{before}</worksheet>")).replace(
        r#"count="1"><tablePart r:id="rId1"/>"#,
        r#"count="2"><tablePart r:id="rId1"/><tablePart r:id="rId2"/>"#,
    );
    assert_eq!(data(&bytes.unwrap()), expected);
}

/// The workbook of the other tests with `sheet` as the part of `Data`.
fn with_data(sheet: &str) -> Vec<u8> {
    let input = workbook();
    let names = zip_names(&input);
    let parts: Vec<(&str, String)> = names
        .iter()
        .map(|name| (name.as_str(), part(&input, name).replace(DATA, sheet)))
        .collect();
    let parts: Vec<(&str, &str)> = parts.iter().map(|(name, xml)| (*name, &**xml)).collect();
    zip(&parts)
}

#[test]
fn a_table_without_a_last_row_on_a_worksheet_the_workbook_had_ends_at_the_row_appended_last() {
    let sales = on_data("addTable", r#","name":"Sales","at":"F1","columns":["x"]"#);
    let rows = |row: &str| on_data("appendRows", &format!(r#","rows":[{row}]"#));
    let one = rows(r#"{"cells":[1]}"#);
    let style = r#"{"op":"style","name":"Bold","font":{"bold":true}}"#;
    let format = on_data("cell", r#","at":"A6","style":"Bold""#);
    let height = on_data("rowHeight", r#","row":5,"height":20"#);
    let cases: [(&[&str], &str); 7] = [
        // The last row of the sheet is 2.
        (&[&sales], "F1:F2"),
        (&[&sales, &one, &one], "F1:F4"),
        // The rows appended before the table, whose header is above them.
        (&[&one, &sales], "F1:F3"),
        // Rows of a height or of a format alone.
        (&[&sales, &height], "F1:F5"),
        (&[style, &sales, &format], "F1:F6"),
        (&[style, &sales, &format, &one], "F1:F7"),
        (&[&sales, &rows(r#"{"row":9,"cells":[]}"#)], "F1:F2"),
    ];
    for (ops, expected) in cases {
        let (_, bytes) = written(&[&[OPEN], ops, &[SAVE]].concat());
        assert_eq!(range(&bytes, 2), expected, "{ops:?}");
    }
}

#[test]
fn the_formats_of_the_header_cells_of_a_worksheet_the_workbook_had_are_kept() {
    let input = existing_cells::workbook_of(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" s="1"><v>5</v></c><c r="B1" s="1"/></row></sheetData></worksheet>"#,
    );
    let op = add("Report", "Sales", "A1", &["x", "y", "z"], "");
    let bold = r#"{"op":"cell","sheet":"Report","at":"B1","style":"Bold"}"#;
    let (_, bytes) = existing_cells::written(&[OPEN, &op, SAVE], &input);
    let sheet = part(&bytes, "xl/worksheets/sheet1.xml");
    let cell = |at: &str, format: &str, name: &str| {
        text(at, name).replace(r#" t="inlineStr""#, &format!(r#"{format} t="inlineStr""#))
    };
    let (_, rows) = sheet.split_once("<sheetData>").unwrap();
    let expected = [
        cell("A1", r#" s="1""#, "x"),
        cell("B1", r#" s="1""#, "y"),
        cell("C1", "", "z"),
    ]
    .concat();
    assert_eq!(
        rows.split_once("</row>").unwrap().0,
        format!(r#"<row r="1">{expected}"#)
    );
    // A later format of a header cell is taken: it writes no value.
    let (report, _) =
        existing_cells::written(&[OPEN, existing_cells::BOLD, &op, bold, SAVE], &input);
    assert_eq!(report["ok"], true);
}

#[test]
fn the_tables_of_a_strict_workbook_are_written_in_the_strict_namespaces() {
    let empty = r#"<worksheet xmlns="http://purl.oclc.org/ooxml/spreadsheetml/main"><sheetData/></worksheet>"#;
    let input = existing_cells::workbook_with(&[("Report", empty)], None, ("", true));
    let op = add("Report", "Sales", "A1", &["x"], "");
    let sheet = r#"{"op":"addSheet","name":"New"}"#;
    let new = add("New", "Other", "A1", &["y"], "");
    let (report, bytes) = run(&[OPEN, &op, sheet, &new, SAVE], Some(&input));
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["diagnostics"], json!([]));
    let bytes = bytes.unwrap();
    let strict = |text: String| {
        text.replace(MAIN, "http://purl.oclc.org/ooxml/spreadsheetml/main")
            .replace(
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
                "http://purl.oclc.org/ooxml/officeDocument/relationships",
            )
    };
    for (number, name, column) in [(1, "Sales", "x"), (2, "Other", "y")] {
        assert_eq!(
            part(&bytes, &format!("xl/tables/table{number}.xml")),
            strict(table(number, name, "A1:A2", &[column]))
        );
        assert_eq!(
            part(
                &bytes,
                &format!("xl/worksheets/_rels/sheet{number}.xml.rels")
            ),
            strict(table_rels(&[number]))
        );
    }
}

#[test]
fn a_session_takes_1024_tables_on_one_sheet_and_16384_columns() {
    // Tables of 16 columns, side by side no more than the sheet is wide: 1,024
    // of them have the most columns in all.
    let mut ops = Vec::new();
    for number in 0..1_024 {
        let (row, column) = (number / 1_000 * 3 + 1, number % 1_000);
        let at = CellRef::new(u16::try_from(column * 16 + 1).unwrap(), row).unwrap();
        let columns: Vec<String> = (0..16).map(|n| format!("c{n}")).collect();
        let columns: Vec<&str> = columns.iter().map(String::as_str).collect();
        let more = format!(r#","lastRow":{}"#, row + 1);
        ops.push(add(
            "Report",
            &format!("Table_{number}"),
            &at.to_string(),
            &columns,
            &more,
        ));
    }
    let ops: Vec<&str> = ops.iter().map(String::as_str).collect();
    let bytes = created(&ops);
    assert_eq!(range(&bytes, 1), "A1:P2");
    let last = part(&bytes, "xl/tables/table1024.xml");
    assert!(last.contains(r#" id="1024" name="Table_1023" "#), "{last}");
    let sheet = part(&bytes, "xl/worksheets/sheet2.xml");
    assert!(sheet.contains(r#"<tableParts count="1024">"#));

    let one = add("Report", "More", "A9", &["x"], "");
    let mut lines = vec![CREATE, ADD];
    lines.extend(&ops);
    lines.push(&one);
    let expected = refused_max("tables_too_many", "addTable", 1_027, "/op", 1_024);
    assert_eq!(found_in(&lines, None), expected);
    // With one table less, a table of 17 columns is one column too many.
    let seventeen: Vec<String> = (0..17).map(|n| format!("c{n}")).collect();
    let seventeen: Vec<&str> = seventeen.iter().map(String::as_str).collect();
    let wide = add("Report", "Wide", "A9", &seventeen, "");
    lines.truncate(1_025);
    lines.push(&wide);
    let expected = refused_max(
        "table_columns_too_many",
        "addTable",
        1_026,
        "/columns",
        16_384,
    );
    assert_eq!(found_in(&lines, None), expected);
    // The tables of a deleted sheet are not counted.
    lines.truncate(1_025);
    let delete = r#"{"op":"deleteSheet","sheet":"Report"}"#;
    lines.extend([r#"{"op":"addSheet","name":"New"}"#, delete]);
    let wide = add("New", "Table_0", "A9", &seventeen, "");
    lines.extend([&*wide, SAVE]);
    let (report, _) = run(&lines, None);
    assert_eq!(report["ok"], true, "{report}");
}
