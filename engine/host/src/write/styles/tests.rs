//! The names of the declared styles: each is taken once, letter case
//! included.

use super::Styles;
use crate::write::fields::OpFault;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_style::Style;

#[test]
fn a_name_is_declared_once_and_names_differing_in_letter_case_are_two_names() {
    let mut styles = Styles::default();
    assert_eq!(styles.declare("Head", Style::default()), Ok(()));
    assert_eq!(styles.declare("head", Style::default()), Ok(()));
    assert_eq!(
        styles.declare("Head", Style::number_format("0")),
        Err(OpFault::at(OpReason::StyleNameTaken, "/name", ""))
    );
}
