//! The order of [`CellRef`]: by row, then by column.

use super::CellRef;

fn cell(text: &str) -> CellRef {
    CellRef::parse(text).unwrap()
}

#[test]
fn cells_are_ordered_by_row_and_then_by_column() {
    let mut cells = [
        cell("A2"),
        cell("C1"),
        cell("B2"),
        cell("A1"),
        cell("XFD1"),
        cell("B1"),
    ];
    cells.sort();
    let sorted: Vec<String> = cells.iter().map(ToString::to_string).collect();
    assert_eq!(sorted, ["A1", "B1", "C1", "XFD1", "A2", "B2"]);
    assert!(cell("XFD1") < cell("A2"));
    assert!(cell("A2") > cell("XFD1"));
    assert_eq!(cell("B2").cmp(&cell("B2")), std::cmp::Ordering::Equal);
}
