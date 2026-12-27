//! The JSON of a formula left out: the value of `formulaOmitted` for each
//! reason.

use super::{FormulaOmitted, StatedFormula};
use crate::support::json;
use serde_json::json;

#[test]
fn each_reason_is_written_as_the_value_of_formula_omitted() {
    let written: Vec<_> = [
        FormulaOmitted::TooLong,
        FormulaOmitted::UnsafeCharacters,
        FormulaOmitted::Shared,
        FormulaOmitted::DataTable,
        FormulaOmitted::Unreadable,
        FormulaOmitted::Limit,
    ]
    .map(|reason| json(&serde_json::to_string(&StatedFormula::Omitted(reason)).unwrap()))
    .into();
    assert_eq!(
        written,
        [
            json!({"formulaOmitted": "tooLong"}),
            json!({"formulaOmitted": "unsafeCharacters"}),
            json!({"formulaOmitted": "shared"}),
            json!({"formulaOmitted": "dataTable"}),
            json!({"formulaOmitted": "unreadable"}),
            json!({"formulaOmitted": "limit"}),
        ]
    );
}
