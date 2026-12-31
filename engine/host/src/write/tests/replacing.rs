//! The one table of a worksheet whose rows `replaceRows` ops replace, end to end
//! through the public functions: the whole table part, with its range over the new
//! rows and its columns in the order of the new header, each with its id. The
//! refusals are in `replacing_refused.rs`.

use super::existing_cells::{BOLD, STYLES, calc_pr, entry, workbook_with};
use super::existing_headers::workbook_of;
use super::existing_rows::{FULL_CALC, NS, R, op, part, replace, sheet_1};
use super::following::{FIRST, after, no_range, sheet, table, table_after};
use crate::support::{rel_of, rels, zip, zip_entry, zip_names};

/// `replaceRows` with the header `header` and `count` rows of numbers.
fn replaced(header: [&str; 3], count: usize) -> String {
    let [a, b, c] = header;
    let numbers = r#",{"cells":[1,2,3]}"#.repeat(count);
    replace(&format!(r#"[{{"cells":["{a}","{b}","{c}"]}}{numbers}]"#))
}

/// The part that [`table`] gives, over `range`, once its columns are in the order
/// `order`: with no condition, no sort and no `insertRow`.
fn expected(range: &str, order: [usize; 3]) -> String {
    let columns = order.map(|column| {
        let id = column * 10;
        format!(r#"<tableColumn id="{id}" name="c{column}"><calculatedColumnFormula>{id}</calculatedColumnFormula></tableColumn>"#)
    });
    format!(
        r#"<table xmlns="{NS}" id="1" name="T1" displayName="T1" ref="{range}"><autoFilter ref="{range}"/><tableColumns count="3">{}</tableColumns></table>"#,
        columns.concat()
    )
}

#[test]
fn the_table_covers_the_new_rows_and_its_columns_keep_their_ids_by_name() {
    let before = table(1, "A1:C3", "");
    let input = workbook_of(&sheet(3, ""), std::slice::from_ref(&before), &[]);
    let bytes = after(&[&replaced(["c3", "c1", "c2"], 2)], &input);
    assert_eq!(entry(&bytes, FIRST), expected("A1:C3", [3, 1, 2]));
    assert_eq!(calc_pr(&bytes).as_deref(), Some(FULL_CALC));
    let row = |number: u32| {
        format!(
            r#"<row r="{number}"><c r="A{number}"><v>1</v></c><c r="B{number}"><v>2</v></c><c r="C{number}"><v>3</v></c></row>"#
        )
    };
    let text =
        |at: &str, text: &str| format!(r#"<c r="{at}" t="inlineStr"><is><t>{text}</t></is></c>"#);
    let header = [text("A1", "c3"), text("B1", "c1"), text("C1", "c2")].concat();
    let sheet = format!(
        r#"<sheetData><row r="1">{header}</row>{}{}</sheetData>"#,
        row(2),
        row(3)
    );
    assert!(sheet_1(&bytes).contains(&sheet), "{}", sheet_1(&bytes));
}

/// A workbook of `count` sheets `S1`, `S2` and so on, three rows each, each with
/// the table of its number over `A1:C3`.
fn sheets_with_a_table(count: usize) -> Vec<u8> {
    let names: Vec<String> = (1..=count).map(|n| format!("S{n}")).collect();
    let rows = sheet(3, "");
    let sheets: Vec<(&str, &str)> = (names.iter())
        .map(|name| (name.as_str(), rows.as_str()))
        .collect();
    let plain = workbook_with(&sheets, Some(STYLES), ("", false));
    let overrides: String = (1..=count)
        .map(|n| {
            format!(r#"<Override PartName="/xl/tables/table{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml"/>"#)
        })
        .collect();
    let mut entries: Vec<(String, String)> = (zip_names(&plain).into_iter())
        .map(|name| {
            let text = zip_entry(&plain, &name).unwrap();
            let text = text.replace("</Types>", &format!("{overrides}</Types>"));
            (name, text)
        })
        .collect();
    for n in 1..=count {
        let target = format!("../tables/table{n}.xml");
        let related = rels(&rel_of("rId1", &format!("{R}/table"), &target));
        entries.push((format!("xl/worksheets/_rels/sheet{n}.xml.rels"), related));
        entries.push((format!("xl/tables/table{n}.xml"), table(n, "A1:C3", "")));
    }
    let entries: Vec<(&str, &str)> = (entries.iter())
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    zip(&entries)
}

#[test]
fn the_rows_of_one_sheet_are_replaced_after_ops_for_many_others_that_have_a_table() {
    let mut lines: Vec<String> = (1..40)
        .map(|n| op("cell", &format!("S{n}"), r#","at":"E1","value":5"#))
        .collect();
    let rows = r#","rows":[{"cells":["c3","c1","c2"]},{"cells":[1,2,3]},{"cells":[1,2,3]}]"#;
    lines.push(op("replaceRows", "S40", rows));
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let bytes = after(&lines, &sheets_with_a_table(40));
    let last = expected("A1:C3", [3, 1, 2]).replace(
        r#"id="1" name="T1" displayName="T1""#,
        r#"id="40" name="T40" displayName="T40""#,
    );
    assert_eq!(entry(&bytes, "xl/tables/table40.xml"), last);
    for n in [1, 39] {
        let part = entry(&bytes, &format!("xl/tables/table{n}.xml"));
        assert_eq!(part, table(n, "A1:C3", ""), "{n}");
    }
}

#[test]
fn the_range_grows_and_shrinks_to_the_last_row_with_a_cell() {
    let before = table(1, "A1:C5", r#" insertRow="1""#);
    let header = ["c1", "c2", "c3"];
    let got = |lines: &[&str]| table_after(&sheet(5, ""), &before, lines);
    for (count, range) in [(0, "A1:C2"), (1, "A1:C2"), (2, "A1:C3"), (9, "A1:C10")] {
        let expected = expected(range, [1, 2, 3]);
        assert_eq!(got(&[&replaced(header, count)]), expected, "{count}");
    }
    // The rows of the later ops, and a last row with a height alone.
    let more = replace(r#"[{"cells":[1]},{"cells":[],"height":30}]"#);
    let expected = expected("A1:C4", [1, 2, 3]);
    assert_eq!(got(&[&replaced(header, 2), &more]), expected);
}

#[test]
fn a_header_in_the_row_before_the_last_of_a_sheet_takes_the_last_row() {
    let before = table(1, "A1048575:C1048576", "");
    let header = r#"[{"row":1048575,"cells":["c1","c2","c3"]}"#;
    for rows in [
        format!("{header}]"),
        format!(r#"{header},{{"cells":[1]}}]"#),
    ] {
        let got = table_after(&sheet(5, ""), &before, &[&replace(&rows)]);
        assert_eq!(got, expected("A1048575:C1048576", [1, 2, 3]), "{rows}");
    }
}

#[test]
fn a_header_given_by_a_later_op_is_that_of_the_table() {
    let before = table(1, "B3:D5", "");
    let title = replace(r#"[{"cells":["A title"]}]"#);
    // Beside the columns of the table, a cell is not compared.
    let header = replace(r#"[{"row":3,"cells":["c1","c2","c3","c1",7]},{"cells":[1,2]}]"#);
    let got = table_after(&sheet(5, ""), &before, &[&title, &header]);
    assert_eq!(got, expected("B3:D4", [2, 3, 1]));
}

#[test]
fn the_names_are_compared_with_their_escapes_undone_and_a_header_may_have_a_format() {
    let before = table(1, "A1:C3", "").replace(r#"name="c2""#, r#"name="a_x000a_&amp;b""#);
    let header =
        replace(r#"[{"cells":["c1",{"string":"a\n&b","style":"Bold"},"c3"]},{"cells":[1]}]"#);
    let got = table_after(&sheet(3, ""), &before, &[BOLD, &header]);
    let expected = expected("A1:C2", [1, 2, 3]).replace(r#"name="c2""#, r#"name="a_x000a_&amp;b""#);
    assert_eq!(got, expected);
}

#[test]
fn the_button_of_a_column_goes_with_it_and_an_icon_filter_does_not_refuse_the_rows() {
    let mc = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    let (from, _) = expected("A1:C3", [1, 2, 3])
        .split_once("<autoFilter")
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .unwrap();
    let from = from.replace(" id=", &format!(r#" xmlns:mc="{mc}" id="#));
    let part = |range: &str, filter: &str, order| {
        let whole = expected("A1:C3", order);
        let (_, columns) = whole.split_once("<tableColumns").unwrap();
        format!(r#"{from}<autoFilter ref="{range}">{filter}</autoFilter><tableColumns{columns}"#)
    };
    let icon = r#"<filterColumn colId="0"><mc:AlternateContent><mc:Choice Requires="x14"><iconFilter/></mc:Choice></mc:AlternateContent></filterColumn>"#;
    let before = part(
        "A1:C3",
        &format!(r#"{icon}<filterColumn colId="1" hiddenButton="1"/>"#),
        [1, 2, 3],
    );
    let got = table_after(&sheet(3, ""), &before, &[&replaced(["c2", "c3", "c1"], 2)]);
    let button = r#"<filterColumn colId="0" hiddenButton="1"/>"#;
    assert_eq!(got, part("A1:C3", button, [2, 3, 1]));
}

#[test]
fn a_sheet_whose_tables_have_no_header_row_is_replaced_and_its_tables_stay() {
    let bare = |number, range| table(number, range, r#" headerRowCount="0""#);
    let tables = [bare(1, "A1:C2"), bare(2, "E1:G2")];
    for count in [1, 2] {
        let bytes = after(
            &[&replace("[]")],
            &workbook_of(&sheet(3, ""), &tables[..count], &[]),
        );
        for (table, number) in tables[..count].iter().zip(1..) {
            assert_eq!(
                entry(&bytes, &format!("xl/tables/table{number}.xml")),
                *table
            );
        }
    }
}

#[test]
fn a_sheet_whose_only_table_gives_no_range_is_replaced_and_its_table_stays() {
    for table in no_range(1) {
        let rows = replaced(["x", "y", "z"], 1);
        assert_eq!(table_after(&sheet(3, ""), &table, &[&rows]), table);
    }
}

#[test]
fn a_formula_beside_the_table_is_accepted_and_a_merge_and_a_filter_that_do_not_touch_it() {
    let before = table(1, "A1:C9", "");
    let header = replace(
        r#"[{"cells":["c1","c2","c3"]},{"cells":[{"formula":"SUM(B1)"},1,1,{"formula":"SEQUENCE(2)"},{"formula":"A1:A2","array":"E2:F2"}]}]"#,
    );
    // Cells of the range the table had, and of a merged range the part had there.
    let merge = op("merge", "Ledger", r#","range":"A3:C3""#);
    let filter = op("autoFilter", "Ledger", r#","range":"B5:F9""#);
    let merges = r#"<mergeCells count="1"><mergeCell ref="A4:C4"/></mergeCells>"#;
    let got = table_after(&sheet(9, merges), &before, &[&merge, &header, &filter]);
    assert_eq!(got, expected("A1:C2", [1, 2, 3]));
}

#[test]
fn a_strict_table_part_with_a_prefix_keeps_its_ids_too() {
    let strict = "http://purl.oclc.org/ooxml/spreadsheetml/main";
    let xml = |range: &str, columns: &str| {
        format!(
            r#"<x:table xmlns:x="{strict}" id="1" name="T1" displayName="T1" ref="{range}"><x:autoFilter ref="{range}"/><x:tableColumns count="2">{columns}</x:tableColumns></x:table>"#
        )
    };
    let (a, b) = (
        r#"<x:tableColumn id="5" name="a"/>"#,
        r#"<x:tableColumn id="9" name="b"/>"#,
    );
    let input = xml("A1:B3", &format!("{a}{b}"));
    let header = replace(r#"[{"cells":["b","a"]}]"#);
    let got = table_after(&part("<sheetData/>"), &input, &[&header]);
    assert_eq!(got, xml("A1:B2", &format!("{b}{a}")));
}
