//! What an error of reading or pushing a row of a `rows`, `appendRows` or
//! `replaceRows` op is as a `Stop`.

use super::{Pushed, rows_stop};
use crate::rows::RowsReadError;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use xlsx_graft_write::WriteError;

fn run(op: &str) -> Run<'_> {
    Run {
        line: 5,
        op,
        cuts: Vec::new(),
        formulas: false,
        changes: 0,
    }
}

#[test]
fn an_error_of_pushing_a_row_other_than_the_callers_mistakes_is_the_engines_failure() {
    let error = RowsReadError::Push {
        index: 0,
        row_given: false,
        error: Pushed::Write(WriteError::Unusable),
    };
    let stop = rows_stop(error, &run("rows"));
    assert!(matches!(stop, Stop::Failed(_)));
}
