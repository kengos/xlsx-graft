//! The refusal each error of the engine's structure edit is: its reason, its
//! place in the op, its hint and its largest position.

use super::{Refusal, defined_fault, of, of_filter_name, of_table_name, sheet_fault};
use crate::write::sheet_op::SheetOp;
use crate::write::stop::{Extra, Stop};
use xlsx_graft_diagnostics::OpRefusal;
use xlsx_graft_write::structure::{
    DefinedNameFault, SheetNameFault, StructureError, TableNameError,
};

fn text(value: &str) -> String {
    value.to_owned()
}

fn delete() -> SheetOp {
    SheetOp::Delete { sheet: text("A") }
}

fn refusal(reason: OpRefusal, pointer: &'static str, hint: &str, max: Option<u64>) -> Refusal {
    Refusal {
        reason,
        pointer,
        hint: text(hint),
        max,
    }
}

#[test]
fn each_error_of_the_engine_is_a_reason_with_its_place_and_hint() {
    use OpRefusal as R;
    let name = text("x");
    let cases = [
        (
            StructureError::SheetNameInvalid {
                name: name.clone(),
                reason: SheetNameFault::TooLong,
            },
            refusal(R::SheetNameInvalid, "/name", "too_long", None),
        ),
        (
            StructureError::SheetNameTaken {
                name: name.clone(),
                other: text("Data"),
            },
            refusal(R::SheetNameTaken, "/name", "Data", None),
        ),
        (
            StructureError::DefinedNameInvalid {
                name: name.clone(),
                reason: DefinedNameFault::Reference,
            },
            refusal(R::DefinedNameInvalid, "/name", "reference", None),
        ),
        (
            StructureError::DefinedNameTable {
                name: name.clone(),
                table: text("Sales"),
            },
            refusal(R::DefinedNameTable, "/name", "Sales", None),
        ),
        (
            StructureError::SheetMissing { name: name.clone() },
            refusal(R::SheetMissing, "/sheet", "", None),
        ),
        (
            StructureError::LastSheet { name: name.clone() },
            refusal(R::LastSheet, "/sheet", "", None),
        ),
        (
            StructureError::LastVisibleSheet { name: name.clone() },
            refusal(R::LastVisibleSheet, "/sheet", "", None),
        ),
        (
            StructureError::SheetHidden { name: name.clone() },
            refusal(R::SheetHidden, "/sheet", "", None),
        ),
        (
            StructureError::SheetIdExhausted,
            refusal(R::SheetIdExhausted, "/name", "", None),
        ),
        (
            StructureError::DefinedNameMissing { name: name.clone() },
            refusal(R::DefinedNameMissing, "/name", "", None),
        ),
        (
            StructureError::DefinedNamesTooMany,
            refusal(R::DefinedNamesTooMany, "/name", "", None),
        ),
        (
            StructureError::FormulaLeadingEquals {
                formula: text("=1"),
            },
            refusal(R::FormulaLeadingEquals, "/formula", "", None),
        ),
        (
            StructureError::FormulaMalformed { formula: text("(") },
            refusal(R::FormulaMalformed, "/formula", "", None),
        ),
        (
            StructureError::FormulaSheetMissing {
                formula: text("Z!A1"),
                sheet: text("Z"),
            },
            refusal(R::FormulaSheetMissing, "/formula", "Z", None),
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(of(error.clone(), &delete()), expected, "{error:?}");
    }
}

#[test]
fn a_missing_sheet_is_the_scope_for_the_ops_of_defined_names() {
    let missing = || StructureError::SheetMissing { name: text("Z") };
    let set = SheetOp::SetName {
        name: text("N"),
        formula: text("1"),
        scope: Some(text("Z")),
    };
    let remove = SheetOp::RemoveName {
        name: text("N"),
        scope: Some(text("Z")),
    };
    for op in [set, remove] {
        assert_eq!(
            of(missing(), &op),
            refusal(OpRefusal::SheetMissing, "/scope", "", None)
        );
    }
}

#[test]
fn the_last_visible_sheet_is_the_state_for_set_sheet_state() {
    let error = || StructureError::LastVisibleSheet { name: text("A") };
    let hide = SheetOp::SetState {
        sheet: text("A"),
        state: xlsx_graft_write::structure::model::SheetState::Hidden,
    };
    assert_eq!(
        of(error(), &hide),
        refusal(OpRefusal::LastVisibleSheet, "/state", "", None)
    );
    assert_eq!(
        of(error(), &delete()),
        refusal(OpRefusal::LastVisibleSheet, "/sheet", "", None)
    );
}

#[test]
fn the_largest_position_is_one_past_the_sheets_to_add_and_the_sheets_to_move() {
    let error = || StructureError::PositionOutOfRange { at: 9, sheets: 3 };
    let add = SheetOp::Add {
        name: text("N"),
        position: Some(10),
    };
    let mv = SheetOp::Move {
        sheet: text("A"),
        position: 10,
    };
    assert_eq!(
        of(error(), &add),
        refusal(OpRefusal::PositionOutOfRange, "/position", "", Some(4))
    );
    assert_eq!(
        of(error(), &mv),
        refusal(OpRefusal::PositionOutOfRange, "/position", "", Some(3))
    );
}

#[test]
fn every_rule_of_a_name_has_its_snake_case_hint() {
    let sheets = [
        (SheetNameFault::Empty, "empty"),
        (SheetNameFault::TooLong, "too_long"),
        (SheetNameFault::Character, "character"),
        (SheetNameFault::Apostrophe, "apostrophe"),
        (SheetNameFault::Control, "control"),
        (SheetNameFault::Reserved, "reserved"),
    ];
    for (fault, hint) in sheets {
        assert_eq!(sheet_fault(fault), hint);
    }
    let defined = [
        (DefinedNameFault::Character, "character"),
        (DefinedNameFault::Xml, "xml"),
        (DefinedNameFault::TooLong, "too_long"),
        (DefinedNameFault::Reference, "reference"),
        (DefinedNameFault::Boolean, "boolean"),
        (DefinedNameFault::ReservedPrefix, "reserved_prefix"),
        (DefinedNameFault::BuiltinScope, "builtin_scope"),
    ];
    for (fault, hint) in defined {
        assert_eq!(defined_fault(fault), hint);
    }
}

/// Asserts that `missing` of the name of a sheet is an `io` failure, whose
/// message is short whatever the length of the name, and which has no `detail`:
/// the name is the workbook's.
fn assert_failed_quoting_the_sheet_short(missing: impl Fn(String) -> Stop) {
    let start = "the workbook has no sheet \"";
    let left = 200 - start.len();
    let long = format!("{start}{}…", "A".repeat(left));
    for (name, message) in [(text("A"), format!("{start}A\"")), ("A".repeat(300), long)] {
        let stop = missing(name);
        let Stop::Failed(failure) = stop else {
            panic!("not a failure: {stop:?}");
        };
        assert_eq!(
            (failure.code, failure.message, failure.detail),
            ("io", message, None)
        );
    }
}

#[test]
fn an_error_of_the_name_of_a_filter_is_a_refusal_of_the_op_or_a_failure_of_the_engine() {
    for (error, reason, pointer, hint) in [
        (
            StructureError::DefinedNamesTooMany,
            OpRefusal::DefinedNamesTooMany,
            "",
            "",
        ),
        (
            StructureError::SheetNameInvalid {
                name: text("a[b"),
                reason: SheetNameFault::Character,
            },
            OpRefusal::SheetNameInvalid,
            "/sheet",
            "character",
        ),
        (
            StructureError::DefinedNameTable {
                name: text("_xlnm._FilterDatabase"),
                table: text("_XLNM._FilterDatabase"),
            },
            OpRefusal::DefinedNameTable,
            "",
            "_XLNM._FilterDatabase",
        ),
    ] {
        let stop = of_filter_name(&error, 7);
        let Stop::Refused(refused) = stop else {
            panic!("not refused: {stop:?}");
        };
        assert_eq!((refused.line, refused.reason), (7, reason));
        assert_eq!(
            (refused.op.as_str(), refused.pointer.as_str()),
            ("autoFilter", pointer)
        );
        assert_eq!(
            (refused.hint.as_str(), refused.extra),
            (hint, Extra::default())
        );
    }
    // The op was applied to the sheet before, so a missing sheet is no fault
    // of the op.
    let missing = |name| of_filter_name(&StructureError::SheetMissing { name }, 7);
    assert_failed_quoting_the_sheet_short(missing);
}

#[test]
fn an_error_of_the_name_of_a_table_is_a_refusal_of_the_op_or_a_failure_of_the_engine() {
    let (name, other) = (text("a1"), text("Sales"));
    let reason = DefinedNameFault::Reference;
    for (error, reason, hint) in [
        (
            TableNameError::Invalid {
                name: name.clone(),
                reason,
            },
            OpRefusal::TableNameInvalid,
            "reference",
        ),
        (
            TableNameError::Taken { name, other },
            OpRefusal::TableNameTaken,
            "Sales",
        ),
    ] {
        let stop = of_table_name(&error, 7);
        let Stop::Refused(refused) = stop else {
            panic!("not refused: {stop:?}");
        };
        assert_eq!((refused.line, refused.reason), (7, reason));
        assert_eq!(
            (refused.op.as_str(), refused.pointer.as_str()),
            ("addTable", "/name")
        );
        assert_eq!(
            (refused.hint.as_str(), refused.extra),
            (hint, Extra::default())
        );
    }
    // The op was applied to the sheet before, so a missing sheet is no fault
    // of the op.
    let missing = |name| of_table_name(&TableNameError::SheetMissing { name }, 7);
    assert_failed_quoting_the_sheet_short(missing);
}
