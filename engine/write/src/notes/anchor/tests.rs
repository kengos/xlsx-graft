//! The `x:Anchor` of a note by its cell and the widths of the columns.

use super::Frames;
use crate::sheet::{ColumnWidth, Columns, NewWorksheet};
use xlsx_graft_cell::CellRef;

/// The anchor of a note on `cell` in a sheet with `widths` (the first column, the
/// last and the characters), written as its part has it.
fn anchor(cell: &str, widths: &[(u16, u16, f64)]) -> String {
    let mut sheet = NewWorksheet::new(false);
    let widths = widths.iter();
    let widths = widths.map(|&(first, last, width)| ColumnWidth::new(first, last, width).unwrap());
    sheet.columns = Some(Columns::new(widths.collect()).unwrap());
    let cell = CellRef::parse(cell).unwrap();
    let anchor = Frames::new(&sheet.column_spans()).anchor(cell);
    anchor.map(|number| number.to_string()).join(", ")
}

/// The characters of a column of 10 pixels, of 79 and of 80.
const TEN: f64 = 1.4;
const SEVENTY_NINE: f64 = 11.25;
const EIGHTY: f64 = 11.4;

#[test]
fn a_frame_is_beside_its_cell_and_within_the_sheet() {
    for (cell, widths, expected) in [
        ("B2", &[][..], "2, 15, 0, 10, 4, 15, 4, 4"),
        ("B1", &[], "2, 15, 0, 2, 4, 15, 3, 16"),
        ("B3", &[], "2, 15, 1, 10, 4, 15, 5, 4"),
        ("B1048576", &[], "2, 15, 1048571, 10, 4, 15, 1048575, 4"),
        ("B1048573", &[], "2, 15, 1048571, 10, 4, 15, 1048575, 4"),
        ("B1048572", &[], "2, 15, 1048570, 10, 4, 15, 1048574, 4"),
        ("XFD5", &[], "16380, 49, 3, 10, 16382, 49, 7, 4"),
        ("B2", &[(1, 16_384, TEN)], "3, 5, 0, 10, 16, 3, 4, 4"),
        // Only A is seen: the frame is one pixel narrower than it.
        ("A1", &[(2, 16_384, 0.0)], "0, 0, 0, 2, 0, 63, 3, 16"),
        // The right side would be the edge of XFD, which is in no column: the
        // frame is on the left. One pixel more has room for it.
        (
            "XFB5",
            &[(16_384, 16_384, SEVENTY_NINE)],
            "16378, 49, 3, 10, 16380, 49, 7, 4",
        ),
        (
            "XFB5",
            &[(16_384, 16_384, EIGHTY)],
            "16382, 15, 3, 10, 16383, 79, 7, 4",
        ),
    ] {
        assert_eq!(anchor(cell, widths), expected, "{cell} {widths:?}");
    }
}

#[test]
fn a_hidden_column_holds_no_side() {
    // C and D are hidden: the frame of B starts in E.
    assert_eq!(anchor("B2", &[(3, 4, 0.0)]), "4, 15, 0, 10, 6, 15, 4, 4");
    // The cell is in a hidden column itself.
    assert_eq!(anchor("B2", &[(1, 2, 0.0)]), "2, 15, 0, 10, 4, 15, 4, 4");
}

#[test]
fn a_sheet_with_no_column_to_see_has_frames_at_its_edge() {
    let edge = "0, 0, 0, 10, 0, 0, 4, 4";
    assert_eq!(anchor("B2", &[(1, 16_384, 0.0)]), edge);
    // One pixel in all.
    let narrow = [(1, 1, 0.08), (2, 16_384, 0.0)];
    assert_eq!(anchor("B2", &narrow), edge);
}
