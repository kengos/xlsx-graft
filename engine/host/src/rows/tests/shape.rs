//! The batch object, its rows and its columns: what is accepted and where a
//! fault is reported.

use super::{decoded, read, reason, refused};
use crate::rows::{ColumnType, JsonAt, JsonKind, RowsJsonReason, ValueForm};
use serde_json::{Value, json};
use xlsx_graft_cell::CellValue;

#[test]
fn a_batch_of_rows_without_columns_is_read_into_rows_of_cells_in_their_columns() {
    let value = json!({"rows": [
        {"row": 2, "cells": ["a", null, 3]},
        {"row": 5, "cells": []},
        {"row": 9, "cells": [null, true]},
    ]});
    let batch = decoded(&value);
    let rows: Vec<_> = batch.rows().collect();
    assert_eq!(
        rows.iter().map(|row| row.number).collect::<Vec<_>>(),
        [2, 5, 9]
    );
    let summary: Vec<Vec<(u16, CellValue<'_>)>> = rows
        .iter()
        .map(|row| row.cells.iter().map(|c| (c.column, c.value)).collect())
        .collect();
    assert_eq!(
        summary,
        [
            vec![(1, CellValue::String("a")), (3, CellValue::Integer(3))],
            vec![],
            vec![(2, CellValue::Bool(true))],
        ]
    );
}

#[test]
fn a_batch_whose_rows_array_is_empty_has_no_rows() {
    let value = json!({"rows": []});
    assert_eq!(decoded(&value).rows().count(), 0);
}

#[test]
fn the_root_that_is_not_an_object_or_has_another_key_is_refused_at_the_root() {
    for (value, expected) in [
        (json!([]), RowsJsonReason::NotObject),
        (json!(null), RowsJsonReason::NotObject),
        (
            json!({"rows": [], "extra": 1}),
            RowsJsonReason::UnknownKey("extra".into()),
        ),
        (json!({}), RowsJsonReason::MissingKey("rows")),
        (json!({"rows": {}}), RowsJsonReason::NotArray),
        (json!({"rows": "x"}), RowsJsonReason::NotArray),
    ] {
        let error = refused(&value);
        assert_eq!(
            (error.at, error.reason),
            (JsonAt::Root, expected),
            "{value}"
        );
    }
}

#[test]
fn a_columns_that_is_not_an_array_is_refused_at_the_key_columns() {
    for columns in [json!({}), json!(null), json!("x"), json!(1)] {
        let value = json!({"columns": columns, "rows": []});
        let error = refused(&value);
        assert_eq!(
            (error.at, error.reason),
            (JsonAt::Columns, RowsJsonReason::NotArray),
            "{value}"
        );
    }
    assert_eq!(JsonAt::Columns.to_string(), "columns");
}

#[test]
fn the_columns_are_checked_before_the_rows() {
    let value = json!({"columns": [1], "rows": 1});
    assert_eq!(refused(&value).at, JsonAt::Column { index: 0 });
}

#[test]
fn a_row_that_is_not_an_object_or_lacks_a_key_is_refused_at_its_position() {
    for (rows, expected) in [
        (json!([1]), RowsJsonReason::NotObject),
        (json!([{}]), RowsJsonReason::MissingKey("cells")),
        (json!([{"row": 1}]), RowsJsonReason::MissingKey("cells")),
        (json!([{"row": 1, "cells": {}}]), RowsJsonReason::NotArray),
        (
            json!([{"row": 1, "cells": [], "style": "x"}]),
            RowsJsonReason::UnknownKey("style".into()),
        ),
    ] {
        let value = json!({"rows": rows});
        let error = refused(&value);
        assert_eq!(
            (error.at, error.reason),
            (JsonAt::Row { index: 0 }, expected),
            "{value}"
        );
    }
    let value = json!({"rows": [{"row": 1, "cells": []}, {"row": 2}]});
    assert_eq!(refused(&value).at, JsonAt::Row { index: 1 });
}

#[test]
fn a_column_is_an_object_of_a_type_and_a_style_only() {
    let columns = json!([
        {},
        {"type": "date"},
        {"style": "text1"},
        {"type": "duration", "style": "date1"}
    ]);
    let value = json!({"columns": columns, "rows": []});
    assert_eq!(decoded(&value).rows().count(), 0);

    for (column, expected) in [
        (json!(3), RowsJsonReason::NotObject),
        (
            json!({"kind": "date"}),
            RowsJsonReason::UnknownKey("kind".into()),
        ),
        (
            json!({"type": "Date"}),
            RowsJsonReason::ColumnType("Date".into()),
        ),
        (
            json!({"type": "dateTime"}),
            RowsJsonReason::ColumnType("dateTime".into()),
        ),
        (
            json!({"type": 1}),
            RowsJsonReason::Mismatch {
                expected: ColumnType::String,
                found: JsonKind::Number,
            },
        ),
        (
            json!({"style": null}),
            RowsJsonReason::Mismatch {
                expected: ColumnType::String,
                found: JsonKind::Null,
            },
        ),
        (
            json!({"style": "nope"}),
            RowsJsonReason::StyleName("nope".into()),
        ),
    ] {
        let value = json!({"columns": [{}, column], "rows": []});
        let error = refused(&value);
        assert_eq!(
            (error.at, error.reason),
            (JsonAt::Column { index: 1 }, expected),
            "{value}"
        );
    }
}

#[test]
fn a_cell_is_refused_at_its_row_its_position_and_the_row_number() {
    let value = json!({"rows": [
        {"row": 4, "cells": [1]},
        {"row": 7, "cells": [1, 2, {"number": "x"}]},
    ]});
    let error = refused(&value);
    assert_eq!(
        error.at,
        JsonAt::Cell {
            row_index: 1,
            cell_index: 2,
            row: 7,
            form: ValueForm::Other,
        }
    );
    assert_eq!(
        error.reason,
        RowsJsonReason::Mismatch {
            expected: ColumnType::Number,
            found: JsonKind::String
        }
    );
}

#[test]
fn columns_are_optional_and_may_be_fewer_than_the_cells() {
    let value = json!({"columns": [{"type": "date"}], "rows": [
        {"row": 1, "cells": ["2024-01-02", "2024-01-02", 5]}
    ]});
    let batch = decoded(&value);
    let cells = batch.rows().next().unwrap().cells;
    assert!(matches!(cells[0].value, CellValue::Date(_)));
    assert_eq!(cells[1].value, CellValue::String("2024-01-02"));
    assert_eq!(cells[2].value, CellValue::Integer(5));
}

#[test]
fn a_batch_with_one_cell_of_the_wrong_kind_is_refused_whole() {
    let value: Value = json!({"rows": [{"row": 1, "cells": [1]}, {"row": 2, "cells": [[]]}]});
    assert!(read(&value, 0).is_err());
    assert!(matches!(reason(&value), RowsJsonReason::Mismatch { .. }));
}
