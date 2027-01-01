//! `addTable` end to end through the public functions: the whole table part,
//! worksheet and relationships of each kind of sheet, the range a table gets,
//! and what the ops after it may do to its header and its name. A workbook
//! the session writes is verified by it, so each success also says that
//! `verify` finds nothing. The refusals and faults are in `add_table_refused.rs`.

use super::auto_filter::{
    ADDED, DATA, MAIN, OPEN, R, SAVE, STRICT, after_sheets, changed, data, found, sheet, workbook,
    written,
};
use super::existing_cells::{STYLES, calc_pr, workbook_with};
use super::existing_rows::{FULL_CALC, LEDGER, part as ledger};
use super::{CREATE, DATES, existing_headers};
use crate::support::{rel_of, rels, zip_entry, zip_names};
use serde_json::json;

const REPORT: &str = r#"{"op":"addSheet","name":"Report"}"#;
const FIRST: &str = "xl/tables/table1.xml";

/// The `addTable` op with the keys `keys` after the `sheet`.
pub(super) fn add(sheet: &str, keys: &str) -> String {
    format!(r#"{{"op":"addTable","sheet":"{sheet}",{keys}}}"#)
}

/// The table part `id` named `name` over `range` with the columns `columns`,
/// filter buttons and the default style.
fn table(id: u32, name: &str, range: &str, columns: &[&str]) -> String {
    let count = columns.len();
    let columns: String = (columns.iter().zip(1..))
        .map(|(column, id)| format!(r#"<tableColumn id="{id}" name="{column}"/>"#))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <table xmlns=\"{MAIN}\" id=\"{id}\" name=\"{name}\" displayName=\"{name}\" ref=\"{range}\" totalsRowShown=\"0\">\
         <autoFilter ref=\"{range}\"/><tableColumns count=\"{count}\">{columns}</tableColumns>\
         <tableStyleInfo name=\"TableStyleMedium2\" showFirstColumn=\"0\" showLastColumn=\"0\" showRowStripes=\"1\" showColumnStripes=\"0\"/></table>"
    )
}

fn part(bytes: &[u8], name: &str) -> String {
    zip_entry(bytes, name).unwrap()
}

/// The Relationships part the engine writes for the relationships `body`.
fn written_rels(body: &str) -> String {
    let declaration = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    format!("{declaration}\r\n{}", rels(body))
}

/// The `ref` of the table part `name`.
fn range_of(bytes: &[u8], name: &str) -> String {
    let xml = part(bytes, name);
    let (_, rest) = xml.split_once(r#" ref=""#).unwrap();
    rest.split_once('"').unwrap().0.to_owned()
}

#[test]
fn a_table_on_a_sheet_the_session_added_covers_the_rows_written_after_it() {
    let lines = [
        CREATE,
        REPORT,
        &add(
            "report",
            r#""name":"Sales","at":"A1","columns":["Item","Amount"]"#,
        ),
        r#"{"op":"rows","sheet":"Report","rows":[{"cells":["a",1]},{"cells":["b",2]}]}"#,
        DATES,
    ];
    let (report, bytes) = written(&lines, None);
    assert_eq!(
        report["sheets"],
        json!([{"name": "Report", "added": true, "firstRow": 1, "lastRow": 3, "rowsOp": null}])
    );
    assert_eq!(
        part(&bytes, FIRST),
        table(1, "Sales", "A1:B3", &["Item", "Amount"])
    );
    assert_eq!(
        part(&bytes, "xl/worksheets/sheet2.xml"),
        format!(
            "{ADDED}{}{}{}{}{}</worksheet>",
            r#"<dimension ref="A1:B3"/><sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/>"#,
            r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="B1" t="inlineStr"><is><t>Amount</t></is></c></row>"#,
            r#"<row r="2"><c r="A2" t="inlineStr"><is><t>a</t></is></c><c r="B2"><v>1</v></c></row>"#,
            r#"<row r="3"><c r="A3" t="inlineStr"><is><t>b</t></is></c><c r="B3"><v>2</v></c></row></sheetData>"#,
            r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts>"#,
        )
    );
    assert!(
        part(&bytes, "xl/worksheets/_rels/sheet2.xml.rels").contains(&rel_of(
            "rId1",
            &format!("{R}/table"),
            "../tables/table1.xml"
        ))
    );
    assert!(part(&bytes, "[Content_Types].xml").contains(
        r#"<Override PartName="/xl/tables/table1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml"/>"#
    ));
    // The op writes texts to a sheet the session added, so the workbook is not
    // asked to be calculated.
    assert_eq!(calc_pr(&bytes), None);
}

/// The numbers of the table parts of `bytes`, as their names have them, in
/// the order of the zip.
fn table_parts(bytes: &[u8]) -> Vec<String> {
    let mut names = zip_names(bytes);
    names.retain(|name| name.starts_with("xl/tables/"));
    names
}

const ITEMS: &str = r#""name":"Items","at":"A1","columns":["Item","Amount"]"#;

#[test]
fn a_table_on_a_sheet_the_workbook_had_covers_its_rows_and_the_ones_appended() {
    let body = format!(
        r#"<sheetData><row r="1"><c r="A1"><v>1</v></c><c r="C1"><v>3</v></c></row><row r="2"><c r="A2"><v>7</v></c></row></sheetData><tableParts xmlns:r="{R}" count="9"><tablePart r:id="rId1"/><tablePart r:id="rId2"/></tableParts>"#
    );
    let input = workbook(&sheet(&body), "");
    let lines = [
        OPEN,
        &add("data", ITEMS),
        r#"{"op":"appendRows","sheet":"Data","rows":[{"cells":["b",2]}]}"#,
        SAVE,
    ];
    let (report, bytes) = written(&lines, Some(&input));
    assert_eq!(
        report["sheets"][0],
        json!({"name": "Data", "added": false, "firstRow": 3, "lastRow": 3, "rowsOp": "appendRows"})
    );
    // The parts and the ids 1 and 2 are those of the tables the sheet had.
    let name = "xl/tables/table3.xml";
    assert_eq!(
        part(&bytes, name),
        table(3, "Items", "A1:B3", &["Item", "Amount"])
    );
    assert_eq!(
        data(&bytes),
        sheet(&format!(
            "{}{}{}{}",
            r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="B1" t="inlineStr"><is><t>Amount</t></is></c><c r="C1"><v>3</v></c></row>"#,
            r#"<row r="2"><c r="A2"><v>7</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>b</t></is></c><c r="B3"><v>2</v></c></row></sheetData>"#,
            format_args!(
                r#"<tableParts xmlns:r="{R}" count="3"><tablePart r:id="rId1"/><tablePart r:id="rId2"/>"#
            ),
            format_args!(r#"<tablePart xmlns:r="{R}" r:id="rId3"/></tableParts>"#),
        ))
    );
    let relationships = "xl/worksheets/_rels/sheet1.xml.rels";
    let added = rel_of("rId3", &format!("{R}/table"), "../tables/table3.xml");
    assert!(part(&bytes, relationships).contains(&added));
    // Values were written, so the workbook is calculated when it is opened.
    assert_eq!(after_sheets(&bytes), FULL_CALC);
    let parts = changed(&input, &bytes);
    assert_eq!(
        parts,
        [
            "[Content_Types].xml",
            "xl/workbook.xml",
            DATA,
            relationships,
            name
        ]
    );
}

#[test]
fn a_strict_workbook_whose_root_has_a_prefix_gets_strict_parts_and_the_prefix() {
    let relationships = "http://purl.oclc.org/ooxml/officeDocument/relationships";
    let root = format!(r#"<x:worksheet xmlns:x="{STRICT}"><x:sheetData/></x:worksheet>"#);
    let input = workbook_with(&[("Data", &root)], None, ("", true));
    let lines = [
        OPEN,
        REPORT,
        &add("Data", r#""name":"Items","at":"B2","columns":["a"]"#),
        &add("Report", r#""name":"Sales","at":"A1","columns":["b"]"#),
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    let strict = |id, name, range, column| table(id, name, range, &[column]).replace(MAIN, STRICT);
    assert_eq!(part(&bytes, FIRST), strict(1, "Items", "B2:B3", "a"));
    assert_eq!(
        part(&bytes, "xl/tables/table2.xml"),
        strict(2, "Sales", "A1:A2", "b")
    );
    assert_eq!(
        data(&bytes),
        format!(
            r#"<x:worksheet xmlns:x="{STRICT}"><x:sheetData><x:row r="2"><x:c r="B2" t="inlineStr"><x:is><x:t>a</x:t></x:is></x:c></x:row></x:sheetData><x:tableParts count="1"><x:tablePart xmlns:r="{relationships}" r:id="rId1"/></x:tableParts></x:worksheet>"#
        )
    );
    for number in [1, 2] {
        let of = part(
            &bytes,
            &format!("xl/worksheets/_rels/sheet{number}.xml.rels"),
        );
        let target = format!("../tables/table{number}.xml");
        let kind = format!("{relationships}/table");
        assert_eq!(of, written_rels(&rel_of("rId1", &kind, &target)));
    }
}

#[test]
fn a_last_row_that_is_given_stays_and_the_style_and_the_buttons_may_be_left_out() {
    let rows = r#"[{"cells":[1]},{"cells":[2]},{"cells":[3]}]"#;
    for style in ["null", r#""none""#] {
        let keys = format!(
            r#""name":"Sales","at":"B2","columns":["a","b"],"lastRow":4,"tableStyle":{style},"filterButtons":false"#
        );
        let lines = [
            CREATE,
            REPORT,
            &add("Report", &keys),
            &format!(r#"{{"op":"rows","sheet":"Report","rows":{rows}}}"#),
            DATES,
        ];
        let (report, bytes) = written(&lines, None);
        assert_eq!(report["sheets"][0]["lastRow"], 5);
        assert_eq!(
            part(&bytes, FIRST),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{}{}",
                format_args!(
                    r#"<table xmlns="{MAIN}" id="1" name="Sales" displayName="Sales" ref="B2:C4" totalsRowShown="0">"#
                ),
                r#"<tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns></table>"#
            ),
            "{style}"
        );
    }
}

#[test]
fn a_table_ends_at_the_last_row_of_a_sheet_the_session_added_with_a_cell_or_a_height() {
    let table = add("Report", r#""name":"Sales","at":"A2","columns":["a"]"#);
    for (rows, last) in [
        ("[]", 3),
        (r#"[{"cells":[1]}]"#, 3),
        (r#"[{"cells":[1]},{"row":8,"cells":[],"height":20}]"#, 8),
        (r#"[{"cells":[1]},{"row":8,"cells":[]}]"#, 3),
    ] {
        let rows = format!(r#"{{"op":"rows","sheet":"Report","rows":{rows}}}"#);
        let (_, bytes) = written(&[CREATE, REPORT, &table, &rows, DATES], None);
        assert_eq!(range_of(&bytes, FIRST), format!("A2:A{last}"), "{rows}");
    }
}

#[test]
fn a_table_ends_at_the_last_row_of_a_sheet_the_workbook_had_whatever_gave_it() {
    let part = ledger(LEDGER);
    let input = workbook_with(&[("Ledger", &part)], Some(STYLES), ("", false));
    let table = add("Ledger", r#""name":"Sales","at":"A1","columns":["a"]"#);
    let bold = r#"{"op":"style","name":"Bold","font":{"bold":true}}"#;
    let on = |op: &str, keys: &str| format!(r#"{{"op":"{op}","sheet":"Ledger",{keys}}}"#);
    for (op, last) in [
        (on("cell", r#""at":"C2","value":1"#), 3),
        (on("cell", r#""at":"C9","value":1"#), 9),
        (on("cell", r#""at":"C9","style":"Bold""#), 9),
        (on("rowHeight", r#""row":9,"height":20"#), 9),
        (on("appendRows", r#""rows":[]"#), 3),
        (
            on("appendRows", r#""rows":[{"row":7,"cells":[],"height":9}]"#),
            7,
        ),
    ] {
        for lines in [
            [OPEN, bold, &op, &table, SAVE],
            [OPEN, bold, &table, &op, SAVE],
        ] {
            let (_, bytes) = written(&lines, Some(&input));
            assert_eq!(range_of(&bytes, FIRST), format!("A1:A{last}"), "{op}");
        }
    }
}

#[test]
fn the_header_keeps_the_formats_of_its_cells_and_takes_a_style_after_the_op() {
    let body =
        r#"<sheetData><row r="1"><c r="A1" s="2"><v>1</v></c><c r="B1" s="1"/></row></sheetData>"#;
    let input = workbook_with(&[("Data", &sheet(body))], Some(STYLES), ("", false));
    let lines = [
        OPEN,
        r#"{"op":"style","name":"Two","numberFormat":"0.00"}"#,
        &add("Data", ITEMS),
        r#"{"op":"cell","sheet":"Data","at":"A1","style":"Two"}"#,
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(
        data(&bytes),
        sheet(&format!(
            r#"<sheetData><row r="1"><c r="A1" s="1" t="inlineStr"><is><t>Item</t></is></c><c r="B1" s="1" t="inlineStr"><is><t>Amount</t></is></c></row></sheetData><tableParts count="1"><tablePart xmlns:r="{R}" r:id="rId1"/></tableParts>"#
        ))
    );
}

#[test]
fn an_escape_in_the_name_of_a_column_is_written_so_that_the_header_and_the_column_agree() {
    let keys = r#""name":"Sales","at":"A1","columns":["a_x000a_<b>"]"#;
    let input = workbook(&sheet("<sheetData/>"), "");
    let lines = [
        OPEN,
        REPORT,
        &add("Report", keys),
        &add("Data", &keys.replace("Sales", "Items")),
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    for name in ["xl/tables/table3.xml", "xl/tables/table4.xml"] {
        let xml = part(&bytes, name);
        assert!(
            xml.contains(r#"<tableColumn id="1" name="a_x005F_x000a_&lt;b&gt;"/>"#),
            "{xml}"
        );
    }
    for name in [DATA, "xl/worksheets/sheet2.xml"] {
        let xml = part(&bytes, name);
        assert!(xml.contains("<t>a_x005F_x000a_&lt;b&gt;</t>"), "{xml}");
    }
}

#[test]
fn tables_are_numbered_in_the_order_of_their_ops_and_follow_a_sheet_that_is_renamed() {
    let input = workbook_with(&[("Data", &sheet("<sheetData/>"))], None, ("", false));
    let table = |sheet: &str, name: &str, at: &str| {
        add(
            sheet,
            &format!(r#""name":"{name}","at":"{at}","columns":["{name}_"]"#),
        )
    };
    let lines = [
        OPEN,
        r#"{"op":"addSheet","name":"Z"}"#,
        r#"{"op":"addSheet","name":"B"}"#,
        &table("Z", "One", "A1"),
        &table("Data", "Two", "C5"),
        &table("B", "Three", "A1"),
        &table("Z", "Four", "C1"),
        &table("Data", "Five", "A1"),
        r#"{"op":"renameSheet","sheet":"Z","name":"A"}"#,
        r#"{"op":"renameSheet","sheet":"Data","name":"Last"}"#,
        r#"{"op":"moveSheet","sheet":"A","position":1}"#,
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    let found: Vec<(String, String)> = (1..=5)
        .map(|number| {
            let xml = part(&bytes, &format!("xl/tables/table{number}.xml"));
            let (_, name) = xml.split_once("displayName=\"").unwrap();
            let name = name.split_once('"').unwrap().0.to_owned();
            assert!(xml.contains(&format!(r#" id="{number}" name="{name}""#)));
            (
                name,
                range_of(&bytes, &format!("xl/tables/table{number}.xml")),
            )
        })
        .collect();
    let expected = [
        ("One", "A1:A2"),
        ("Two", "C5:C6"),
        ("Three", "A1:A2"),
        ("Four", "C1:C2"),
        ("Five", "A1:A5"),
    ];
    assert_eq!(found, expected.map(|(a, b)| (a.to_owned(), b.to_owned())));
    let tables = |numbers: &[u8]| {
        let kind = format!("{R}/table");
        let relationships = (numbers.iter().zip(1..)).map(|(number, id)| {
            let target = format!("../tables/table{number}.xml");
            rel_of(&format!("rId{id}"), &kind, &target)
        });
        written_rels(&relationships.collect::<String>())
    };
    for (number, held) in [(1, &[2, 5][..]), (2, &[1, 4]), (3, &[3])] {
        let of = part(
            &bytes,
            &format!("xl/worksheets/_rels/sheet{number}.xml.rels"),
        );
        assert_eq!(of, tables(held), "sheet{number}");
    }
}

#[test]
fn the_1024_tables_a_session_adds_at_most_are_all_saved_on_one_sheet() {
    let input = workbook_with(&[("Report", &sheet("<sheetData/>"))], None, ("", false));
    let activate = r#"{"op":"activateSheet","sheet":"Report"}"#;
    for ([first, second], save, input, worksheet) in [
        ([CREATE, REPORT], DATES, None, "xl/worksheets/sheet2.xml"),
        ([OPEN, activate], SAVE, Some(input.as_slice()), DATA),
    ] {
        // Each is two rows of column A.
        let tables: Vec<String> = (1..=1024)
            .map(|number| {
                let (top, last) = (number * 2 - 1, number * 2);
                let keys = format!(
                    r#""name":"T_{number}","at":"A{top}","columns":["c{number}"],"lastRow":{last}"#
                );
                add("Report", &keys)
            })
            .collect();
        let mut lines = vec![first, second];
        lines.extend(tables.iter().map(String::as_str));
        lines.push(save);
        let (_, bytes) = written(&lines, input);
        assert_eq!(table_parts(&bytes).len(), 1024);
        assert_eq!(
            part(&bytes, "xl/tables/table1024.xml"),
            table(1024, "T_1024", "A2047:A2048", &["c1024"])
        );
        let xml = part(&bytes, worksheet);
        assert!(xml.contains(r#"<tableParts count="1024"><tablePart "#));
        assert_eq!(xml.matches("<tablePart ").count(), 1024);
        assert!(xml.contains(r#"r:id="rId1024"/></tableParts>"#));
        let one_more = add("Report", r#""name":"More","at":"A2049","columns":["c"]"#);
        lines.insert(lines.len() - 1, &one_more);
        assert_eq!(
            found(&lines, input),
            json!({
                "code": "op_refused",
                "args": {"reason": "tables_too_many", "op": "addTable", "hint": "", "max": 1024},
                "location": {"line": 1027, "pointer": "/op"},
            })
        );
    }
}

#[test]
fn a_sheet_that_is_deleted_takes_its_tables_and_frees_their_names() {
    let input = workbook(&sheet("<sheetData/>"), "");
    let on = |sheet: &str, name: &str| {
        add(
            sheet,
            &format!(r#""name":"{name}","at":"A1","columns":["a"]"#),
        )
    };
    let lines = [
        OPEN,
        REPORT,
        &on("Report", "One"),
        &on("Data", "Two"),
        &on("Plain", "Three"),
        r#"{"op":"deleteSheet","sheet":"Report"}"#,
        r#"{"op":"deleteSheet","sheet":"Data"}"#,
        r#"{"op":"addSheet","name":"Report"}"#,
        &on("Report", "two"),
        r#"{"op":"setDefinedName","name":"One","formula":"Plain!$A$1"}"#,
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    // The names of the parts of the sheet deleted, 1 and 2, are not used again.
    assert_eq!(
        table_parts(&bytes),
        ["xl/tables/table3.xml", "xl/tables/table4.xml"]
    );
    assert_eq!(
        part(&bytes, "xl/tables/table3.xml"),
        table(3, "Three", "A1:A2", &["a"])
    );
    assert_eq!(
        part(&bytes, "xl/tables/table4.xml"),
        table(4, "two", "A1:A2", &["a"])
    );
}

#[test]
fn a_table_is_taken_beside_merged_cells_and_a_filter_that_were_removed_in_time() {
    let body = concat!(
        r#"<sheetData/><autoFilter ref="A1:B9"/>"#,
        r#"<mergeCells count="1"><mergeCell ref="A2:B2"/></mergeCells>"#
    );
    let input = workbook(&sheet(body), "");
    let on = |op: &str, keys: &str| format!(r#"{{"op":"{op}","sheet":"Data",{keys}}}"#);
    let lines = [
        OPEN,
        &on("merge", r#""range":"A3:B3""#),
        &on("merge", r#""range":"A4:B4","clearValues":true"#),
        &on("autoFilter", r#""range":"A1:C3""#),
        &add("Data", ITEMS),
        &on("unmerge", r#""range":"A2:B2""#),
        &on("unmerge", r#""range":"A3:B3""#),
        &on("unmerge", r#""range":"A4:B4""#),
        &on("autoFilter", r#""range":null"#),
        SAVE,
    ];
    let (_, bytes) = written(&lines, Some(&input));
    assert_eq!(range_of(&bytes, "xl/tables/table3.xml"), "A1:B4");
}

#[test]
fn a_pivot_cache_of_the_sheet_is_refreshed_when_the_workbook_is_opened() {
    let cache = concat!(
        r#"<pivotCacheDefinition xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" invalid="1">"#,
        r#"<cacheSource type="worksheet"><worksheetSource ref="A1:A1" sheet="Notes"/></cacheSource>"#,
        r#"<cacheFields count="0"/></pivotCacheDefinition>"#,
    );
    let input = existing_headers::workbook(LEDGER, &[], &[cache]);
    let refreshed = |sheet: &str| {
        let table = add(sheet, r#""name":"Sales","at":"D1","columns":["a"]"#);
        let (_, bytes) = written(&[OPEN, &table, SAVE], Some(&input));
        part(&bytes, "xl/pivotCache/pivotCacheDefinition1.xml").contains(r#"refreshOnLoad="1""#)
    };
    assert_eq!((refreshed("Notes"), refreshed("Ledger")), (true, false));
}
