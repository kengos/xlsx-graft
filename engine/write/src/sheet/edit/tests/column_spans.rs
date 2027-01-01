//! `column_spans`: how many pixels wide each column is, by the calls, the
//! `cols` of the part, its `sheetFormatPr`, and when none says.

use super::{package, part, sheet, zip};
use crate::WriteLimits;
use crate::sheet::{ColumnSpans, ColumnWidth, Columns, NewWorksheet, SheetEdit};
use xlsx_graft_diagnostics::Diagnostics;

/// The first column, the last and the pixels of each run.
type Spans = Vec<(u16, u16, u32)>;

fn listed(spans: &ColumnSpans) -> Spans {
    let spans = spans.iter();
    spans
        .map(|span| (span.first, span.last, span.pixels))
        .collect()
}

/// The spans of the sheet `xml` after `act`.
fn spans(xml: &str, act: impl FnOnce(&mut SheetEdit)) -> Spans {
    let mut package = package(zip(&[xml], &[]));
    let limits = WriteLimits::default();
    let mut diagnostics = Diagnostics::new();
    let edit = SheetEdit::open(&mut package, &part(super::SHEET), &limits, &mut diagnostics);
    let mut edit = edit.unwrap().unwrap();
    act(&mut edit);
    listed(&edit.column_spans(&mut package).unwrap())
}

/// Those of a part that has `before` in front of its `sheetData`.
fn of(before: &str) -> Spans {
    spans(&sheet(&format!("{before}<sheetData/>")), |_| {})
}

#[test]
fn a_part_that_says_nothing_has_columns_of_64_pixels() {
    assert_eq!(of(""), [(1, 16_384, 64)]);
    // What comes after the `sheetData` is not read.
    let late = sheet(r#"<sheetData/><cols><col min="1" max="2" width="1"/></cols>"#);
    assert_eq!(spans(&late, |_| {}), [(1, 16_384, 64)]);
    // Nor is what is no element.
    assert_eq!(of("\n<!-- cols -->"), [(1, 16_384, 64)]);
    // No `sheetData` at all.
    let none = sheet(r#"<sheetFormatPr defaultColWidth="1.4"/>"#);
    assert_eq!(spans(&none, |_| {}), [(1, 16_384, 10)]);
}

#[test]
fn the_cols_come_before_the_default_width() {
    let cols = r#"<sheetFormatPr defaultRowHeight="15" defaultColWidth="1.4"/><cols><col min="2" max="3" width="11.25"/><col min="5" max="5" width="9" hidden="1"/><col min="6" max="7" hidden="true"></col><col min="8" max="8" style="1" hidden="0"/><col min="16384" max="16384" width="255"/></cols>"#;
    assert_eq!(
        of(cols),
        [
            (1, 1, 10),
            (2, 3, 79),
            (4, 4, 10),
            (5, 5, 0),
            (6, 7, 0),
            (8, 8, 10),
            (9, 16_383, 10),
            (16_384, 16_384, 1785),
        ]
    );
}

#[test]
fn a_col_that_says_nothing_that_can_be_read_is_not_there() {
    for col in [
        r#"<col min="2" max="3" width="255.1"/>"#,
        r#"<col min="2" max="3" width="-1"/>"#,
        // Hidden, but for no columns that can be read.
        r#"<col min="3" max="2" hidden="1"/>"#,
        r#"<col min="2" max="3" width="NaN"/>"#,
        r#"<col min="2" max="3" width="wide"/>"#,
        r#"<col min="3" max="2" width="5"/>"#,
        r#"<col min="2" max="16385" width="5"/>"#,
        r#"<col max="3" width="5"/>"#,
        r#"<x:col xmlns:x="urn:x" min="2" max="3" width="5"/>"#,
    ] {
        assert_eq!(of(&format!("<cols>{col}</cols>")), [(1, 16_384, 64)]);
    }
    for default in ["256", "inf", ""] {
        let format = format!(r#"<sheetFormatPr defaultColWidth="{default}"/>"#);
        assert_eq!(of(&format), [(1, 16_384, 64)]);
    }
    // One that does not start after those before it, in the next `cols` too.
    let cols = r#"<cols><col min="2" max="5" width="0"/><col min="5" max="9" width="1.4"/></cols><cols><col min="1" max="1" width="1.4"/><col min="6" max="6" width="1.4"/></cols>"#;
    assert_eq!(
        of(cols),
        [(1, 1, 64), (2, 5, 0), (6, 6, 10), (7, 16_384, 64)]
    );
    // A `col` that is not a child of the `cols` of the root.
    let deep = r#"<drawing><col min="1" max="1" width="0"/></drawing><cols><x><col min="2" max="2" width="0"/></x></cols>"#;
    assert_eq!(of(deep), [(1, 16_384, 64)]);
}

#[test]
fn a_hidden_col_has_no_pixels_whatever_its_width() {
    let cols = r#"<cols><col min="2" max="3" width="300" hidden="1"/><col min="3" max="4" width="wide" hidden="1"/><col min="5" max="5" width="-1" hidden="1"/></cols>"#;
    // The second does not start after the first.
    assert_eq!(
        of(cols),
        [
            (1, 1, 64),
            (2, 3, 0),
            (4, 4, 64),
            (5, 5, 0),
            (6, 16_384, 64)
        ]
    );
}

#[test]
fn the_base_width_makes_the_default_when_no_default_width_can_be_read() {
    for (format, pixels) in [
        (r#"baseColWidth="0""#, 8),
        (r#"baseColWidth="8""#, 64),
        (r#"baseColWidth=" 9 ""#, 72),
        (r#"baseColWidth="255""#, 1_792),
        (r#"baseColWidth="10" defaultColWidth="256""#, 80),
        (r#"baseColWidth="10" defaultColWidth="0""#, 0),
        (r#"baseColWidth="256""#, 64),
        (r#"baseColWidth="1.5""#, 64),
        (r#"baseColWidth="-1""#, 64),
        (r#"baseColWidth="""#, 64),
    ] {
        let format = format!("<sheetFormatPr {format}/>");
        assert_eq!(of(&format), [(1, 16_384, pixels)], "{format}");
    }
}

#[test]
fn the_widths_of_the_calls_come_first() {
    let xml = sheet(
        r#"<sheetFormatPr defaultColWidth="11.25"/><cols><col min="2" max="6" width="0"/></cols><sheetData/>"#,
    );
    let got = spans(&xml, |edit| {
        edit.set_column_width(1, 2, Some(1.4)).unwrap();
        // No width of its own: the default, not that of the `col`.
        edit.set_column_width(4, 5, None).unwrap();
    });
    assert_eq!(
        got,
        [
            (1, 1, 10),
            (2, 2, 10),
            (3, 3, 0),
            (4, 5, 79),
            (6, 6, 0),
            (7, 16_384, 79)
        ]
    );
}

#[test]
fn a_hidden_column_comes_before_the_widths_of_the_calls() {
    let xml = sheet(
        r#"<cols><col min="2" max="5" width="9" hidden="1"/><col min="6" max="6" hidden=" true "/><col min="7" max="7" width="0"/></cols><sheetData/>"#,
    );
    let got = spans(&xml, |edit| {
        edit.set_column_width(1, 3, Some(1.4)).unwrap();
        edit.set_column_width(5, 7, None).unwrap();
    });
    let pixels = |column: u16| {
        let mut spans = got.iter();
        let span = spans.find(|(first, last, _)| (*first..=*last).contains(&column));
        span.unwrap().2
    };
    let first: Vec<u32> = (1..=8).map(pixels).collect();
    assert_eq!(first, [10, 0, 0, 0, 0, 0, 64, 64]);
}

#[test]
fn a_part_that_is_not_in_the_package_has_the_widths_of_the_calls() {
    let edit = super::open(&sheet(r#"<cols><col min="1" max="1" width="0"/></cols>"#));
    let mut other = package(zip(&[], &[]));
    let spans = edit.column_spans(&mut other).unwrap();
    assert_eq!(listed(&spans), [(1, 16_384, 64)]);
}

#[test]
fn a_new_worksheet_has_the_widths_of_its_columns() {
    let mut new = NewWorksheet::new(false);
    assert_eq!(listed(&new.column_spans()), [(1, 16_384, 64)]);
    let widths = [(2, 2, 1.4), (4, 16_384, 0.0)];
    let widths = widths.map(|(first, last, width)| ColumnWidth::new(first, last, width).unwrap());
    new.columns = Some(Columns::new(widths.into()).unwrap());
    assert_eq!(
        listed(&new.column_spans()),
        [(1, 1, 64), (2, 2, 10), (3, 3, 64), (4, 16_384, 0)]
    );
}
