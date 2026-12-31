//! The order of the columns against every order of the same names, and the
//! range of a table at the ends of a sheet.

use super::{column_order, replaced_range};
use proptest::prelude::*;
use xlsx_graft_write::sheet::CellRange;

/// Names of a few letters, some of them the same.
fn names() -> impl Strategy<Value = Vec<String>> {
    proptest::collection::vec("[ab]{1,2}", 0..5)
}

/// Whether the list has a name twice.
fn twice(names: &[String]) -> bool {
    (0..names.len()).any(|at| names[..at].contains(&names[at]))
}

proptest! {
    #[test]
    fn the_order_gives_the_cells_from_the_columns_exactly_when_they_are_the_same_names(
        columns in names(),
        cells in names(),
        number in proptest::option::weighted(0.1, 0..5_usize),
    ) {
        let mut given: Vec<Option<String>> = cells.iter().cloned().map(Some).collect();
        let number = number.filter(|&at| at < given.len());
        number.into_iter().for_each(|at| given[at] = None);
        let sorted = |names: &[String]| {
            let mut names = names.to_vec();
            names.sort();
            names
        };
        let same = number.is_none() && !twice(&columns) && sorted(&columns) == sorted(&cells);
        match column_order(&columns, &given) {
            None => prop_assert!(!same),
            Some(order) => {
                prop_assert!(same);
                let moved: Vec<String> = order.iter().map(|&at| columns[at].clone()).collect();
                prop_assert_eq!(moved, cells);
            }
        }
    }
}

#[test]
fn the_range_ends_at_the_last_row_and_has_a_row_below_the_header_where_the_sheet_has_one() {
    let range = |header: &str, last| {
        let header = CellRange::parse(header).unwrap();
        replaced_range(header, last).to_string()
    };
    assert_eq!(range("B3:D3", 3), "B3:D4");
    assert_eq!(range("B3:D3", 4), "B3:D4");
    assert_eq!(range("B3:D3", 5), "B3:D5");
    assert_eq!(range("A1048575:B1048575", 1_048_575), "A1048575:B1048576");
    assert_eq!(range("A1048576:B1048576", 1_048_576), "A1048576:B1048576");
}
