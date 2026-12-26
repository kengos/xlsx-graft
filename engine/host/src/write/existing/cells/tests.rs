//! `overlay_of` and `cell_stop`: which style an op lays over its cell's
//! format, and the errors of writing the cell that are not a date out of
//! range.

use super::{cell_stop, overlay_of};
use crate::write::content_op::CellOp;
use crate::write::existing::ExistingOp;
use crate::write::op_run::Run;
use crate::write::stop::Stop;
use crate::write::styles::Styles;
use serde_json::{Value, json};
use xlsx_graft_cell::CellRef;
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_style::{Font, Style};
use xlsx_graft_write::sheet::{CellValueReason, SheetError};

fn bold() -> Style {
    Style {
        font: Some(Font {
            bold: Some(true),
            ..Font::default()
        }),
        ..Style::default()
    }
}

fn cell(tagged: Value, replace_format: bool) -> ExistingOp {
    ExistingOp::Cell(CellOp {
        at: CellRef::parse("B3").unwrap(),
        replace_format,
        tagged,
    })
}

#[test]
fn only_a_cell_op_with_a_declared_style_that_keeps_the_format_has_a_style_to_lay_over_it() {
    let mut styles = Styles::default();
    styles.declare("Bold", bold()).unwrap();
    let style = json!({"style": "Bold", "value": 1});
    assert_eq!(
        overlay_of(&cell(style.clone(), false), &styles),
        Some(bold())
    );
    // The format is replaced, so nothing is laid over it.
    assert_eq!(overlay_of(&cell(style, true), &styles), None);
    // No style, a style no op declared, a style that is not a string, and an
    // op that is not a `cell` op.
    for tagged in [
        json!({"value": 1}),
        json!({"style": "Nope"}),
        json!({"style": 1}),
    ] {
        assert_eq!(
            overlay_of(&cell(tagged.clone(), false), &styles),
            None,
            "{tagged}"
        );
    }
    assert_eq!(overlay_of(&ExistingOp::Unprotect, &styles), None);
}

#[test]
fn an_error_of_the_engine_that_is_not_a_date_out_of_range_is_a_failure_of_the_engine() {
    let run = Run {
        line: 4,
        op: "cell",
        cuts: Vec::new(),
        formulas: false,
        changes: 0,
    };
    let at = CellRef::parse("B3").unwrap();
    let date = SheetError::CellValue {
        at,
        reason: CellValueReason::DateOutOfRange,
    };
    let Stop::Refused(refused) = cell_stop(date, &run) else {
        panic!("not refused");
    };
    assert_eq!(
        (refused.line, refused.pointer.as_str(), refused.reason),
        (4, "", OpRefusal::DateOutOfRange)
    );
    let number = SheetError::CellValue {
        at,
        reason: CellValueReason::NotFinite,
    };
    assert!(matches!(cell_stop(number, &run), Stop::Failed(_)));
    assert!(matches!(
        cell_stop(SheetError::RowsReplaced, &run),
        Stop::Failed(_)
    ));
}
