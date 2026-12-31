//! `HeaderNames`: the strings kept of the one row and columns of the cells.

use super::HeaderNames;
use xlsx_graft_cell::CellValue;
use xlsx_graft_write::sheet::CellRange;
use xlsx_graft_write::{Row, RowCell};

#[test]
fn the_strings_of_the_cells_are_kept_and_no_other_cell_or_row() {
    let mut header = HeaderNames::of(CellRange::parse("B3:E3").unwrap());
    let string = |column, text| RowCell::new(column, None, CellValue::String(text));
    header.take(&Row::new(2, &[string(2, "above")]));
    assert_eq!(header.names(), []);
    let number = RowCell::new(3, None, CellValue::Integer(1));
    let cells = [
        string(1, "left"),
        string(2, "b"),
        number,
        string(5, "e"),
        string(6, "right"),
    ];
    header.take(&Row::new(3, &cells));
    header.take(&Row::new(4, &[string(2, "below")]));
    let text = |text: &str| Some(text.to_owned());
    assert_eq!(header.names(), [text("b"), None, None, text("e")]);
}
