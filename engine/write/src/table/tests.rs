//! The content of the part of a new table, compared whole.

use super::NewTable;
use super::new::TableContent;
use crate::PartWriter;
use crate::sheet::CellRange;

/// The part of `table`, the table 1, as text.
fn text(table: NewTable, strict: bool) -> String {
    let mut out = Vec::new();
    let mut content = TableContent {
        table,
        id: 1,
        strict,
    };
    content.write(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The table `Sales` of two columns on `A1:B3`.
fn sales() -> NewTable {
    NewTable {
        name: "Sales".to_owned(),
        range: CellRange::parse("A1:B3").unwrap(),
        columns: vec!["Item".to_owned(), "Amount".to_owned()],
        style: Some("TableStyleMedium2".to_owned()),
        filter_buttons: true,
    }
}

#[test]
fn a_table_is_written_with_its_filter_its_columns_and_its_style() {
    assert_eq!(
        text(sales(), false),
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
            r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="1" name="Sales" displayName="Sales" ref="A1:B3" totalsRowShown="0">"#,
            r#"<autoFilter ref="A1:B3"/>"#,
            r#"<tableColumns count="2"><tableColumn id="1" name="Item"/><tableColumn id="2" name="Amount"/></tableColumns>"#,
            r#"<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/>"#,
            "</table>",
        )
    );
}

#[test]
fn a_strict_table_with_no_buttons_and_no_style_escapes_its_texts() {
    let table = NewTable {
        name: "_x0041_".to_owned(),
        range: CellRange::parse("B2:B3").unwrap(),
        columns: vec!["<a & \"_x0041_\">".to_owned()],
        style: None,
        filter_buttons: false,
    };
    assert_eq!(
        text(table, true),
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
            r#"<table xmlns="http://purl.oclc.org/ooxml/spreadsheetml/main" id="1" name="_x005F_x0041_" displayName="_x005F_x0041_" ref="B2:B3" totalsRowShown="0">"#,
            r#"<tableColumns count="1"><tableColumn id="1" name="&lt;a &amp; &quot;_x005F_x0041_&quot;&gt;"/></tableColumns>"#,
            "</table>",
        )
    );
}
