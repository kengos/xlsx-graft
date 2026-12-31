//! The part of a table written with each `TableChange`, compared whole, and
//! the parts that are refused.

use super::{TableChange, TableEdit};
use crate::sheet::CellRange;
use crate::{PartRewriter, WriteError, WriteLimits};

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// The part `xml` written with `change`.
fn rewrite(change: TableChange, xml: &str) -> Result<String, WriteError> {
    let mut out = Vec::new();
    let mut edit = TableEdit::new(change, WriteLimits::default());
    edit.rewrite(&mut xml.as_bytes(), &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

fn range(text: &str) -> CellRange {
    CellRange::parse(text).unwrap()
}

fn rows(text: &str, columns: &[usize]) -> TableChange {
    TableChange::Rows {
        range: range(text),
        columns: columns.to_vec(),
    }
}

/// The part of a table on `A1:C3` with a filter that has a condition, a sort,
/// a calculated column and a comment between its columns.
const TABLE: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n",
    r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id='7' name="T" insertRow="1" ref="A1:C3" totalsRowShown="0">"#,
    r#"<autoFilter ref="A1:C3" x:uid="{1}" xmlns:x="urn:x"><filterColumn colId="0"><filters><filter val="1"/></filters></filterColumn>"#,
    r#"<sortState ref="A2:C3"/></autoFilter>"#,
    r#"<sortState ref="A2:C3"><sortCondition ref="A2:A3"/></sortState>"#,
    r#"<tableColumns count="3"><tableColumn id="4" name="a"/><!-- c --><tableColumn id="9" name="b">"#,
    r#"<calculatedColumnFormula>T[[#This Row],[a]]*2</calculatedColumnFormula></tableColumn>"#,
    r#" <tableColumn id="2" name="c" dataDxfId="3" /></tableColumns>"#,
    r#"<tableStyleInfo name="TableStyleMedium2"/><extLst><ext uri="u"/></extLst></table>"#,
);

#[test]
fn a_range_changes_the_ref_of_the_table_and_of_its_filter_and_removes_the_insert_row() {
    let expected = (TABLE.replace(r#" insertRow="1""#, ""))
        .replace(r#"id='7'"#, r#"id="7""#)
        .replace(r#"ref="A1:C3""#, r#"ref="A1:C9""#);
    let got = rewrite(TableChange::Range(range("A1:C9")), TABLE).unwrap();
    assert_eq!(got, expected);
}

#[test]
fn the_insert_row_alone_is_removed_from_a_part_of_any_form() {
    let got = rewrite(TableChange::InsertRow, TABLE).unwrap();
    let expected = (TABLE.replace(r#" insertRow="1""#, "")).replace(r#"id='7'"#, r#"id="7""#);
    assert_eq!(got, expected);
    let twice = format!(
        r#"<x:table xmlns:x="{NS}" insertRow="true" ref="A1:B2"><x:autoFilter ref="A1:B2"/><x:autoFilter ref="A1:B2"/></x:table>"#
    );
    let got = rewrite(TableChange::InsertRow, &twice).unwrap();
    assert_eq!(got, twice.replace(r#" insertRow="true""#, ""));
}

#[test]
fn rows_move_the_columns_with_all_they_hold_and_leave_out_the_conditions_and_the_sort() {
    let expected = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n",
        r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="7" name="T" ref="A1:C2" totalsRowShown="0">"#,
        r#"<autoFilter ref="A1:C2" x:uid="{1}" xmlns:x="urn:x"/>"#,
        r#"<tableColumns count="3"><tableColumn id="2" name="c" dataDxfId="3" /><!-- c --><tableColumn id="4" name="a"/>"#,
        r#" <tableColumn id="9" name="b">"#,
        r#"<calculatedColumnFormula>T[[#This Row],[a]]*2</calculatedColumnFormula></tableColumn></tableColumns>"#,
        r#"<tableStyleInfo name="TableStyleMedium2"/><extLst><ext uri="u"/></extLst></table>"#,
    );
    assert_eq!(rewrite(rows("A1:C2", &[2, 0, 1]), TABLE).unwrap(), expected);
}

#[test]
fn rows_of_a_table_with_empty_elements_and_a_prefix_are_written() {
    let xml = format!(
        r#"<x:table xmlns:x="{NS}" ref="A1:B2"><x:autoFilter ref="A1:B2"/><x:sortState ref="A2:B2"/><x:tableColumns count="2"><x:tableColumn id="1" name="a"/><x:tableColumn id="2" name="b"></x:tableColumn></x:tableColumns></x:table>"#
    );
    let expected = format!(
        r#"<x:table xmlns:x="{NS}" ref="A1:B7"><x:autoFilter ref="A1:B7"/><x:tableColumns count="2"><x:tableColumn id="2" name="b"></x:tableColumn><x:tableColumn id="1" name="a"/></x:tableColumns></x:table>"#
    );
    assert_eq!(rewrite(rows("A1:B7", &[1, 0]), &xml).unwrap(), expected);
}

#[test]
fn what_is_between_the_columns_stays_in_its_place_and_what_they_hold_is_not_changed() {
    let (first, second) = (
        r#"<tableColumn name='a' id = "1"><x:e xmlns:x="urn:x"><![CDATA[<&]]>&amp;&#65;<x:e /></x:e></tableColumn>"#,
        "<tableColumn\n name=\"b\"/>",
    );
    let table = |one: &str, two: &str| {
        format!(
            r#"<table xmlns="{NS}" ref="A1:B2"><tableColumns> <?p i?><!-- 1 -->{one}<!-- 2 --> <o:x xmlns:o="urn:o"><tableColumn/>t</o:x>{two} <!-- 3 --></tableColumns><tableStyleInfo/></table>"#
        )
    };
    let xml = table(first, second);
    assert_eq!(rewrite(rows("A1:B2", &[0, 1]), &xml).unwrap(), xml);
    let moved = table(second, first);
    assert_eq!(rewrite(rows("A1:B2", &[1, 0]), &xml).unwrap(), moved);
}

/// The refusal of the part `xml` with `change`: its code and its message.
fn refusal(change: TableChange, xml: &str) -> (String, String) {
    match rewrite(change, xml) {
        Err(WriteError::Invalid(found)) => (found.code().to_string(), found.message().to_string()),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn columns_that_are_not_those_of_the_part_are_refused() {
    let columns: &[&[usize]] = &[&[0, 1], &[0, 1, 2, 3], &[0, 1, 1], &[0, 1, 3], &[]];
    for columns in columns {
        let (code, message) = refusal(rows("A1:C2", columns), TABLE);
        assert_eq!(code, "xml_schema_invalid");
        assert!(message.contains("tableColumns"), "{message}");
    }
    let empty = format!(r#"<table xmlns="{NS}" ref="A1:A2"><tableColumns/></table>"#);
    let (code, _) = refusal(rows("A1:A2", &[0]), &empty);
    assert_eq!(code, "xml_schema_invalid");
}

#[test]
fn a_part_that_is_not_of_the_form_of_the_schema_is_refused() {
    let table = |body: &str| format!(r#"<table xmlns="{NS}" ref="A1:A2">{body}</table>"#);
    for (xml, name) in [
        (r#"<other ref="A1:A2"/>"#.to_owned(), "other"),
        (table("<autoFilter/><autoFilter/>"), "autoFilter"),
        (table("<tableColumns/><sortState/>"), "sortState"),
        (table("<tableColumns><other/></tableColumns>"), "other"),
    ] {
        for change in [TableChange::Range(range("A1:A3")), rows("A1:A3", &[])] {
            let (code, message) = refusal(change, &xml);
            assert_eq!(code, "xml_schema_invalid", "{xml}");
            assert!(message.contains(name), "{message}");
        }
    }
}

#[test]
fn a_part_that_is_not_well_formed_is_refused() {
    for xml in [
        "<table>".to_owned(),
        format!(r#"<table xmlns="{NS}"><autoFilter><a></autoFilter></table>"#),
        format!(r#"<table xmlns="{NS}"><tableColumns><tableColumn>"#),
    ] {
        for change in [TableChange::InsertRow, rows("A1:A3", &[0])] {
            assert!(
                matches!(rewrite(change, &xml), Err(WriteError::Invalid(_))),
                "{xml}"
            );
        }
    }
}
