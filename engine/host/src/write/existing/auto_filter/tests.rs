//! `refusal_at`: the refusal of the range of an `autoFilter` op, and an error
//! that the ops were checked for.

use super::refusal_at;
use crate::write::stop::Stop;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::sheet::{CellRange, SheetError};

#[test]
fn a_range_over_a_table_is_refused_and_another_error_is_a_failure_of_the_engine() {
    let range = |text| CellRange::parse(text).unwrap();
    let error = SheetError::AutoFilterTable {
        range: range("A1:C3"),
        table: range("C3:D5"),
    };
    let Stop::Refused(refused) = refusal_at(7, &error) else {
        panic!("not refused");
    };
    assert_eq!(
        (refused.line, &*refused.op, &*refused.pointer),
        (7, "autoFilter", "/range")
    );
    assert_eq!(
        (refused.reason, &*refused.hint),
        (OpRefusal::AutoFilterTable, "C3:D5")
    );
    assert!(matches!(
        refusal_at(7, &SheetError::PasswordEmpty),
        Stop::Failed(_)
    ));
}
