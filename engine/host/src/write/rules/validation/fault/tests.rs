//! The errors of the engine that no op can cause, so no test of a session
//! gives them: a bound of a type its rule does not take, a number a bound
//! cannot hold, and the failure of the scratch storage of a sheet.

use super::{of_rule, of_sheet, of_write};
use crate::write::content_op::{Bound, Comparison, Operands, Operator, ValidationKind};
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::WriteError;
use xlsx_graft_write::sheet::{CellValueReason, DataValidationError, SheetError};

fn run() -> Run<'static> {
    Run {
        line: 4,
        op: "dataValidation",
        cuts: Vec::new(),
        formulas: false,
        changes: 0,
    }
}

fn whole() -> ValidationKind {
    ValidationKind::Whole(Comparison {
        operator: Operator::Equal,
        operands: Operands::One(Bound::Integer(1)),
    })
}

/// The message of the failure `stop` is; panics when it is none.
fn failure(stop: Stop) -> String {
    let Stop::Failed(failure) = stop else {
        panic!("not a failure: {stop:?}");
    };
    format!("{failure:?}")
}

#[test]
fn a_number_a_bound_cannot_hold_is_inexact_integer_at_the_bound() {
    let error = DataValidationError::BoundValue {
        index: 0,
        reason: CellValueReason::InexactInteger,
    };
    let Stop::Invalid { line, op, fault } = of_rule(&run(), &whole(), &error) else {
        panic!("not an invalid op");
    };
    assert_eq!((line, op.as_str()), (4, "dataValidation"));
    assert_eq!(
        (fault.reason, fault.pointer.as_deref(), fault.hint.as_str()),
        (OpReason::InexactInteger, Some("/value"), "")
    );
}

#[test]
fn an_error_that_reading_the_op_rules_out_is_a_failure_of_the_engine() {
    let not_finite = DataValidationError::BoundValue {
        index: 0,
        reason: CellValueReason::NotFinite,
    };
    let kind = DataValidationError::BoundKind { index: 0 };
    for error in [not_finite, kind] {
        let text = error.to_string();
        assert!(failure(of_rule(&run(), &whole(), &error)).contains(&text));
    }
    let spool = WriteError::Spool(std::io::Error::other("full").into());
    assert!(failure(of_write(&run(), spool)).contains("full"));
    let error = SheetError::SqrefEmpty;
    let text = error.to_string();
    assert!(failure(of_sheet(&run(), error)).contains(&text));
}
