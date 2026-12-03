//! What each visitor of a cell, a column and a row says it reads.

use super::{CellVisitor, CellsVisitor, ColumnVisitor, RowVisitor, ScalarVisitor};
use serde::de::Expected;

fn says(visitor: &dyn Expected) -> String {
    visitor.to_string()
}

#[test]
fn each_visitor_says_what_it_reads() {
    assert_eq!(says(&ScalarVisitor), "a JSON value");
    assert_eq!(says(&CellVisitor), "a cell");
    assert_eq!(says(&CellsVisitor), "the cells of a row");
    assert_eq!(says(&ColumnVisitor), "a column");
    assert_eq!(says(&RowVisitor), "a row");
}
