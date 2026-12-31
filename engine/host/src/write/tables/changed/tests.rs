//! `ChangedTables`: a part is the same in any letter case.

use super::ChangedTables;
use xlsx_graft_package::PartName;
use xlsx_graft_write::table::{TableChange, TableEdit};

#[test]
fn a_part_is_found_in_any_letter_case_once_an_edit_was_made_for_it() {
    let part = |name: &str| PartName::parse(name).unwrap();
    let edit = |name: &str| TableEdit {
        part: part(name),
        change: TableChange::FillInsertRow,
    };
    let mut changed = ChangedTables::default();
    assert!(!changed.has(&part("/xl/tables/table1.xml")));
    changed.add(&[edit("/xl/tables/table1.xml"), edit("/xl/tables/Table2.xml")]);
    changed.add(&[]);
    for name in [
        "/xl/tables/table1.xml",
        "/XL/Tables/TABLE1.xml",
        "/xl/tables/table2.xml",
    ] {
        assert!(changed.has(&part(name)), "{name}");
    }
    assert!(!changed.has(&part("/xl/tables/table3.xml")));
}
