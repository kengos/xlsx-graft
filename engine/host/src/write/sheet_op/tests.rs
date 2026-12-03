//! The sheet ops read from their JSON: the keys each takes, the faults with
//! their reason, pointer and hint, and the name and position each gives back.

use super::{SheetOp, read};
use crate::write::fields::OpFault;
use crate::write::op;
use serde_json::{Value, json};
use xlsx_graft_diagnostics::OpReason;
use xlsx_graft_write::structure::model::SheetState;

fn op_of(value: &Value) -> Result<Option<SheetOp>, OpFault> {
    read(&op::read(1, value.to_string().into_bytes()).unwrap())
}

fn fault(reason: OpReason, pointer: &str, hint: &str) -> Result<Option<SheetOp>, OpFault> {
    Err(OpFault::at(reason, pointer, hint))
}

fn some(op: SheetOp) -> Result<Option<SheetOp>, OpFault> {
    Ok(Some(op))
}

fn text(value: &str) -> String {
    value.to_owned()
}

#[test]
fn each_sheet_op_is_read_with_its_keys_and_gives_back_its_name() {
    let cases = [
        (
            json!({"op": "addSheet", "name": "A", "position": 2}),
            SheetOp::Add {
                name: text("A"),
                position: Some(2),
            },
            "addSheet",
        ),
        (
            json!({"op": "addSheet", "name": "A"}),
            SheetOp::Add {
                name: text("A"),
                position: None,
            },
            "addSheet",
        ),
        (
            json!({"op": "renameSheet", "sheet": "A", "name": "B"}),
            SheetOp::Rename {
                sheet: text("A"),
                name: text("B"),
            },
            "renameSheet",
        ),
        (
            json!({"op": "deleteSheet", "sheet": "A"}),
            SheetOp::Delete { sheet: text("A") },
            "deleteSheet",
        ),
        (
            json!({"op": "moveSheet", "sheet": "A", "position": 3}),
            SheetOp::Move {
                sheet: text("A"),
                position: 3,
            },
            "moveSheet",
        ),
        (
            json!({"op": "setSheetState", "sheet": "A", "state": "veryHidden"}),
            SheetOp::SetState {
                sheet: text("A"),
                state: SheetState::VeryHidden,
            },
            "setSheetState",
        ),
        (
            json!({"op": "activateSheet", "sheet": "A"}),
            SheetOp::Activate { sheet: text("A") },
            "activateSheet",
        ),
        (
            json!({"op": "setDefinedName", "name": "N", "formula": "A!$A$1", "scope": "A"}),
            SheetOp::SetName {
                name: text("N"),
                formula: text("A!$A$1"),
                scope: Some(text("A")),
            },
            "setDefinedName",
        ),
        (
            json!({"op": "removeDefinedName", "name": "N"}),
            SheetOp::RemoveName {
                name: text("N"),
                scope: None,
            },
            "removeDefinedName",
        ),
    ];
    for (value, expected, name) in cases {
        let found = op_of(&value);
        assert_eq!(found, some(expected.clone()), "{value}");
        assert_eq!(expected.name(), name);
    }
}

#[test]
fn only_add_and_move_give_a_position() {
    let position = |value: Value| op_of(&value).unwrap().unwrap().position();
    assert_eq!(
        position(json!({"op": "addSheet", "name": "A", "position": 4})),
        Some(4)
    );
    assert_eq!(position(json!({"op": "addSheet", "name": "A"})), None);
    assert_eq!(
        position(json!({"op": "moveSheet", "sheet": "A", "position": 0})),
        Some(0)
    );
    assert_eq!(position(json!({"op": "deleteSheet", "sheet": "A"})), None);
}

#[test]
fn a_name_that_is_not_a_sheet_op_is_none() {
    assert_eq!(op_of(&json!({"op": "save"})), Ok(None));
    assert_eq!(op_of(&json!({"op": "style"})), Ok(None));
    assert_eq!(op_of(&json!({"op": "add_sheet", "name": 3})), Ok(None));
}

#[test]
fn a_key_the_op_does_not_take_is_the_first_fault() {
    assert_eq!(
        op_of(&json!({"op": "addSheet", "name": "A", "sheet": "B"})),
        fault(OpReason::UnknownKey, "/sheet", "")
    );
    assert_eq!(
        op_of(&json!({"op": "deleteSheet", "name": 1, "sheet": 2})),
        fault(OpReason::UnknownKey, "/name", "")
    );
}

#[test]
fn a_key_that_is_missing_or_of_the_wrong_type_is_required_or_wrong_type() {
    assert_eq!(
        op_of(&json!({"op": "addSheet"})),
        fault(OpReason::Required, "", "name")
    );
    assert_eq!(
        op_of(&json!({"op": "addSheet", "name": 3})),
        fault(OpReason::WrongType, "/name", "a string")
    );
    assert_eq!(
        op_of(&json!({"op": "moveSheet", "sheet": "A"})),
        fault(OpReason::Required, "", "position")
    );
    assert_eq!(
        op_of(&json!({"op": "setSheetState", "sheet": "A"})),
        fault(OpReason::Required, "", "state")
    );
    assert_eq!(
        op_of(&json!({"op": "setDefinedName", "name": "N"})),
        fault(OpReason::Required, "", "formula")
    );
    assert_eq!(
        op_of(&json!({"op": "removeDefinedName", "name": "N", "scope": 1})),
        fault(OpReason::WrongType, "/scope", "a string")
    );
}

#[test]
fn a_position_that_is_not_a_whole_number_is_wrong_type() {
    for position in [json!(-1), json!(1.5), json!("1"), json!(null)] {
        assert_eq!(
            op_of(&json!({"op": "addSheet", "name": "A", "position": position})),
            fault(OpReason::WrongType, "/position", "an integer"),
            "{position}"
        );
    }
}

#[test]
fn a_state_is_one_of_the_three_spellings_and_a_snake_case_one_is_hinted() {
    for (state, expected) in [
        ("visible", SheetState::Visible),
        ("hidden", SheetState::Hidden),
        ("veryHidden", SheetState::VeryHidden),
    ] {
        let found = op_of(&json!({"op": "setSheetState", "sheet": "A", "state": state}));
        assert_eq!(
            found,
            some(SheetOp::SetState {
                sheet: text("A"),
                state: expected
            })
        );
    }
    let state = |state: &str| op_of(&json!({"op": "setSheetState", "sheet": "A", "state": state}));
    assert_eq!(
        state("very_hidden"),
        fault(OpReason::UnknownValue, "/state", "veryHidden")
    );
    assert_eq!(state("Hidden"), fault(OpReason::UnknownValue, "/state", ""));
    assert_eq!(
        state("some_other"),
        fault(OpReason::UnknownValue, "/state", "")
    );
}
