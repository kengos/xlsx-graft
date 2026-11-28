//! The limits: a row's number, the cells of a row and the declared columns,
//! each at its largest admitted value and one past it.

use super::{decoded, reason, refused};
use crate::rows::{JsonAt, RowsJsonReason};
use serde_json::json;

#[test]
fn the_row_numbers_1_and_1048576_are_read() {
    let value = json!({"rows": [
        {"row": 1, "cells": [1]},
        {"row": 1_048_576, "cells": [1]},
    ]});
    let rows: Vec<_> = decoded(&value).rows().map(|row| row.number).collect();
    assert_eq!(rows, [1, 1_048_576]);
}

#[test]
fn a_row_number_that_is_not_an_integer_from_1_to_1048576_is_refused() {
    for row in [
        json!(0),
        json!(-1),
        json!(1_048_577),
        json!(4_294_967_297_u64),
        json!(u64::MAX),
        json!(1.5),
        json!(2.5),
        json!(0.0),
        json!(-0.0),
        json!(-2.0),
        json!(1_048_577.0),
        json!(1e300),
        json!("3"),
        json!(null),
        json!(true),
    ] {
        let value = json!({"rows": [{"row": row, "cells": []}]});
        let error = refused(&value);
        assert_eq!(
            (error.at, error.reason),
            (JsonAt::Row { index: 0 }, RowsJsonReason::RowNumber),
            "{row}"
        );
    }
}

#[test]
fn a_row_of_16384_cells_is_read_and_a_row_of_16385_is_refused() {
    let mut cells = vec![json!(1); 16_384];
    let value = json!({"rows": [{"row": 1, "cells": cells}]});
    let batch = decoded(&value);
    let row = batch.rows().next().unwrap();
    assert_eq!(row.cells.len(), 16_384);
    assert_eq!(row.cells.last().unwrap().column, 16_384);

    cells.push(json!(1));
    let value = json!({"rows": [{"row": 1, "cells": cells}]});
    let error = refused(&value);
    assert_eq!(
        (error.at, error.reason),
        (JsonAt::Row { index: 0 }, RowsJsonReason::TooManyCells)
    );
}

#[test]
fn up_to_16384_columns_are_declared_and_16385_are_refused() {
    let mut columns = vec![json!({}); 16_384];
    let value = json!({"columns": columns, "rows": []});
    assert_eq!(decoded(&value).rows().count(), 0);

    columns.push(json!({}));
    let value = json!({"columns": columns, "rows": []});
    let error = refused(&value);
    assert_eq!(
        (error.at, error.reason),
        (
            JsonAt::Column { index: 16_384 },
            RowsJsonReason::TooManyCells
        )
    );
}

#[test]
fn a_row_that_is_not_after_the_one_before_it_is_decoded() {
    let value = json!({"rows": [
        {"row": 5, "cells": [1]},
        {"row": 5, "cells": [1]},
        {"row": 2, "cells": [1]},
    ]});
    assert_eq!(decoded(&value).rows().count(), 3);
}

#[test]
fn a_row_number_written_with_a_zero_fraction_is_read_as_the_integer_it_is() {
    let value: serde_json::Value = serde_json::from_str(
        r#"{"rows": [
            {"row": 2.0, "cells": []},
            {"row": 1e1, "cells": []},
            {"row": 1048575.0, "cells": []},
            {"row": 1048576.0, "cells": []}
        ]}"#,
    )
    .unwrap();
    let rows: Vec<_> = decoded(&value).rows().map(|row| row.number).collect();
    assert_eq!(rows, [2, 10, 1_048_575, 1_048_576]);
    let value: serde_json::Value =
        serde_json::from_str(r#"{"rows": [{"row": 1.0, "cells": []}]}"#).unwrap();
    assert_eq!(decoded(&value).rows().next().unwrap().number, 1);
}

#[test]
fn a_row_number_is_checked_before_the_key_cells_is_checked_to_be_present() {
    let value = json!({"rows": [{"row": 0}]});
    assert_eq!(reason(&value), RowsJsonReason::RowNumber);
}
