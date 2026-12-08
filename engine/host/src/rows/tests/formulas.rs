//! The tag `formula` with its keys `array` and `result`: what each is read
//! as, which keys only a formula cell has, and where each fault is reported.

use super::{lookups, one_cell, only, reason, refused, styles};
use crate::rows::{
    ColumnType, JsonAt, JsonKind, Lookups, RowsJsonError, RowsJsonReason, RowsReadError, ValueForm,
    read_rows,
};
use serde_json::{Value, json};
use std::convert::Infallible;
use std::num::NonZeroU32;
use xlsx_graft_cell::{CellRef, CellValue, FormulaKind, FormulaResult};
use xlsx_graft_write::formula::FormulaError;

fn cell(cell: &Value) -> Value {
    one_cell(&json!([]), cell)
}

/// The value of the cell at A1 that `json` makes.
fn value(json: &Value) -> CellValue<'static> {
    let batch = super::decoded(&cell(json));
    only(&batch).unwrap().value
}

fn a1() -> CellRef {
    CellRef::new(1, 1).unwrap()
}

#[test]
fn an_ordinary_formula_is_read_with_the_result_it_is_given_or_none() {
    for (json, result) in [
        (json!({"formula": "SUM(B1:B3)"}), None),
        (
            json!({"formula": "SUM(B1:B3)", "result": 6}),
            Some(FormulaResult::Number(6.0)),
        ),
        (
            json!({"formula": "SUM(B1:B3)", "result": 0.5}),
            Some(FormulaResult::Number(0.5)),
        ),
        (
            json!({"formula": "SUM(B1:B3)", "result": "six"}),
            Some(FormulaResult::String("six")),
        ),
        (
            json!({"formula": "SUM(B1:B3)", "result": false}),
            Some(FormulaResult::Bool(false)),
        ),
    ] {
        assert_eq!(
            value(&json),
            CellValue::Formula {
                text: "SUM(B1:B3)",
                kind: FormulaKind::Normal,
                result,
            },
            "{json}"
        );
    }
}

#[test]
fn an_array_is_a_range_whose_top_left_cell_is_the_cell_of_the_formula() {
    let c3 = CellRef::new(3, 3).unwrap();
    for (array, last) in [("A1", a1()), ("A1:C3", c3), ("C3:A1", c3)] {
        let json = json!({"formula": "A2:C4*2", "array": array});
        assert_eq!(
            value(&json),
            CellValue::Formula {
                text: "A2:C4*2",
                kind: FormulaKind::Array { last },
                result: None,
            },
            "{array}"
        );
    }
}

#[test]
fn a_formula_that_spills_is_a_dynamic_array_numbered_by_the_lookups() {
    let c3 = CellRef::new(3, 3).unwrap();
    for (extra, last) in [(json!({}), a1()), (json!({"array": "A1:C3"}), c3)] {
        let mut json = json!({"formula": "SEQUENCE(3,3)"});
        json.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        assert_eq!(
            value(&json),
            CellValue::Formula {
                text: "_xlfn.SEQUENCE(3,3)",
                kind: FormulaKind::DynamicArray {
                    last,
                    metadata: NonZeroU32::MIN,
                },
                result: None,
            },
            "{json}"
        );
    }
}

#[test]
fn the_number_of_the_metadata_is_asked_only_for_a_formula_that_spills_and_is_the_one_given() {
    let asked = std::cell::Cell::new(0_u32);
    let dynamic_array = || {
        asked.set(asked.get() + 1);
        NonZeroU32::new(7).unwrap()
    };
    let lookups = Lookups {
        style: &styles,
        dynamic_array: &dynamic_array,
        formula_results: true,
    };
    let read = |formula: &str| {
        let json = cell(&json!({"formula": formula})).to_string();
        let mut kind = None;
        let outcome = read_rows(json.as_bytes(), &lookups, 0, &mut |row| {
            if let CellValue::Formula { kind: found, .. } = row.cells[0].value {
                kind = Some(found);
            }
            Ok::<(), Infallible>(())
        });
        assert!(matches!(outcome, Ok(())));
        (asked.get(), kind.unwrap())
    };
    assert_eq!(read("SUM(B1:B3)"), (0, FormulaKind::Normal));
    let spill = FormulaKind::DynamicArray {
        last: a1(),
        metadata: NonZeroU32::new(7).unwrap(),
    };
    assert_eq!(read("SEQUENCE(3)"), (1, spill));
}

#[test]
fn a_result_is_left_out_when_the_lookups_say_results_are_not_written() {
    let no_results = Lookups {
        formula_results: false,
        ..lookups(&styles)
    };
    let json = cell(&json!({"formula": "SUM(B1:B3)", "result": 6})).to_string();
    let mut pushed = 0;
    let outcome = read_rows(json.as_bytes(), &no_results, 0, &mut |row| {
        let formula = CellValue::Formula {
            text: "SUM(B1:B3)",
            kind: FormulaKind::Normal,
            result: None,
        };
        assert_eq!(row.cells[0].value, formula);
        pushed += 1;
        Ok::<(), Infallible>(())
    });
    assert!(matches!(outcome, Ok(())));
    assert_eq!(pushed, 1);
    // It is checked all the same.
    let json = cell(&json!({"formula": "SUM(B1:B3)", "result": null})).to_string();
    let outcome = read_rows(json.as_bytes(), &no_results, 0, &mut |_| {
        Ok::<(), Infallible>(())
    });
    let Err(RowsReadError::Json(error)) = outcome else {
        panic!("not refused");
    };
    let at = JsonAt::Cell {
        row_index: 0,
        cell_index: 0,
        row: 1,
        form: ValueForm::Other,
    };
    let reason = RowsJsonReason::ResultType {
        found: JsonKind::Null,
    };
    assert_eq!(error, RowsJsonError { at, reason });
}

#[test]
fn a_formula_the_engine_refuses_is_refused_with_its_reason() {
    for (formula, expected) in [
        ("=A1", FormulaError::LeadingEquals),
        (
            "SUM (A1)",
            FormulaError::SpaceBeforeParen {
                name: "SUM".to_owned(),
            },
        ),
    ] {
        assert_eq!(
            reason(&cell(&json!({"formula": formula}))),
            RowsJsonReason::Formula(expected),
            "{formula}"
        );
    }
}

#[test]
fn the_faults_of_a_formula_cell_come_in_the_order_formula_array_result() {
    let a2 = json!({"formula": "SUM(B1:B3)", "array": "A2:B2", "result": null});
    assert_eq!(reason(&cell(&a2)), RowsJsonReason::ArrayNotAtCell(a1()));
    let json = json!({"formula": "SUM(B1:B3)", "array": "nope", "result": null});
    assert_eq!(reason(&cell(&json)), RowsJsonReason::ArrayRange);
    let json = json!({"formula": "SUM(B1:B3)", "array": 1, "result": null});
    assert_eq!(
        reason(&cell(&json)),
        RowsJsonReason::Mismatch {
            expected: ColumnType::String,
            found: JsonKind::Number,
        }
    );
    for (result, found) in [
        (json!(null), JsonKind::Null),
        (json!([1]), JsonKind::Array),
        (json!({"a": 1}), JsonKind::Object),
    ] {
        let json = json!({"formula": "SUM(B1:B3)", "result": result});
        assert_eq!(reason(&cell(&json)), RowsJsonReason::ResultType { found });
    }
    let json = json!({"formula": 5, "array": "nope"});
    assert_eq!(
        reason(&cell(&json)),
        RowsJsonReason::Mismatch {
            expected: ColumnType::String,
            found: JsonKind::Number,
        }
    );
    // A cell at C1 is not the top-left cell of A1:C3.
    let row = json!({"rows": [{"row": 1, "cells": [null, null,
        {"formula": "SUM(B1:B3)", "array": "A1:C3"}]}]});
    assert_eq!(
        refused(&row).reason,
        RowsJsonReason::ArrayNotAtCell(CellRef::new(3, 1).unwrap())
    );
}

#[test]
fn a_result_of_a_number_past_2_to_the_53_is_refused_as_a_cells_number_is() {
    let json = json!({"formula": "A1", "result": 9_007_199_254_740_993_i64});
    assert_eq!(reason(&cell(&json)), RowsJsonReason::InexactInteger);
}

#[test]
fn array_and_result_are_keys_of_a_formula_cell_only() {
    for json in [
        json!({"string": "a", "array": "A1"}),
        json!({"string": "a", "result": 1}),
        json!({"array": "A1"}),
        json!({"result": 1}),
    ] {
        let found = reason(&cell(&json));
        let key = if json.get("array").is_some() {
            "array"
        } else {
            "result"
        };
        assert_eq!(found, RowsJsonReason::UnknownKey(key.to_owned()), "{json}");
    }
    let both = json!({"string": "a", "array": "A1", "result": 1});
    assert_eq!(
        reason(&cell(&both)),
        RowsJsonReason::UnknownKey("array".to_owned())
    );
    assert_eq!(
        value(&json!({"style": "text1", "formula": "A2"})),
        CellValue::Formula {
            text: "A2",
            kind: FormulaKind::Normal,
            result: None,
        }
    );
    assert_eq!(
        value(&json!({"formula": "A2", "result": "x"})),
        CellValue::Formula {
            text: "A2",
            kind: FormulaKind::Normal,
            result: Some(FormulaResult::String("x")),
        }
    );
}
