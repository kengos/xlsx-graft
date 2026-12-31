//! `table_message`: a reason that is not about a table. The sentence of each
//! reason is in `op/tests.rs`.

use super::table_message;
use crate::{Echo, OpRefusal, OptionalNumber};

#[test]
fn a_reason_that_is_not_about_a_table_is_its_code() {
    let message = table_message(OpRefusal::LastSheet, &Echo::new(""), OptionalNumber(None));
    assert_eq!(message, "last_sheet");
}
