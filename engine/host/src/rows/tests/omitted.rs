//! `RowsBatch::decode_after` and the rows whose `row` is left out: a row
//! without `row` is the row after the one before it (the first is the row
//! after `last_row`), and one that would pass row 1,048,576 is refused.

use super::{decoded, refused, styles};
use crate::rows::{JsonAt, RowsBatch, RowsJsonReason};
use serde_json::{Value, json};

/// The row numbers of `value` read after `last_row`.
fn numbers_after(value: &Value, last_row: u32) -> Vec<u32> {
    let batch = RowsBatch::decode_after(value, &styles, last_row).unwrap();
    batch.rows().map(|row| row.number).collect()
}

/// The error `value` is refused with when read after `last_row`.
fn refused_after(value: &Value, last_row: u32) -> (JsonAt, RowsJsonReason) {
    let error = RowsBatch::decode_after(value, &styles, last_row).unwrap_err();
    (error.at, error.reason)
}

#[test]
fn a_row_without_row_is_the_row_after_the_one_before_it_and_the_first_is_row_1() {
    let value = json!({"rows": [
        {"cells": [1]},
        {"cells": [2]},
        {"row": 7, "cells": [3]},
        {"cells": [4]},
        {"row": 2, "cells": [5]},
        {"cells": [6]},
    ]});
    let numbers: Vec<_> = decoded(&value).rows().map(|row| row.number).collect();
    assert_eq!(numbers, [1, 2, 7, 8, 2, 3]);
}

#[test]
fn decode_numbers_rows_left_out_from_row_1_as_decode_after_with_last_row_0() {
    let value = json!({"rows": [{"cells": [1]}, {"cells": []}, {"row": 5, "cells": [2]}]});
    assert_eq!(numbers_after(&value, 0), [1, 2, 5]);
}

#[test]
fn the_first_row_without_row_is_the_row_after_last_row() {
    let value = json!({"rows": [{"cells": [1]}, {"row": 20, "cells": [2]}, {"cells": [3]}]});
    assert_eq!(numbers_after(&value, 10), [11, 20, 21]);
    // A row with its `row` is as it is whatever `last_row` is.
    let value = json!({"rows": [{"row": 3, "cells": [1]}]});
    assert_eq!(numbers_after(&value, 10), [3]);
    // A batch with no row has none.
    assert_eq!(numbers_after(&json!({"rows": []}), 10), Vec::<u32>::new());
}

#[test]
fn a_row_after_row_1048576_is_refused_at_the_row_that_would_be_there() {
    let value = json!({"rows": [{"cells": [1]}, {"cells": [2]}]});
    assert_eq!(numbers_after(&value, 1_048_574), [1_048_575, 1_048_576]);
    let value = json!({"rows": [{"cells": [1]}, {"cells": [2]}, {"cells": [3]}]});
    assert_eq!(
        refused_after(&value, 1_048_574),
        (JsonAt::Row { index: 2 }, RowsJsonReason::RowNumber)
    );
    let value = json!({"rows": [{"cells": [1]}]});
    for last_row in [1_048_576, 1_048_577, u32::MAX] {
        assert_eq!(
            refused_after(&value, last_row),
            (JsonAt::Row { index: 0 }, RowsJsonReason::RowNumber),
            "{last_row}"
        );
    }
    // After a row 1,048,576 that is written out.
    let value = json!({"rows": [{"row": 1_048_576, "cells": [1]}, {"cells": [2]}]});
    assert_eq!(
        refused(&value),
        crate::rows::RowsJsonError {
            at: JsonAt::Row { index: 1 },
            reason: RowsJsonReason::RowNumber,
        }
    );
}

#[test]
fn a_row_without_row_still_needs_its_cells_and_a_row_with_a_wrong_row_is_refused() {
    let value = json!({"rows": [{"cells": [1]}, {}]});
    assert_eq!(
        refused_after(&value, 0),
        (
            JsonAt::Row { index: 1 },
            RowsJsonReason::MissingKey("cells")
        )
    );
    let value = json!({"rows": [{"cells": [1]}, {"row": 0, "cells": []}]});
    assert_eq!(
        refused_after(&value, 0),
        (JsonAt::Row { index: 1 }, RowsJsonReason::RowNumber)
    );
}

#[test]
fn a_cell_of_a_row_without_row_is_reported_with_the_number_it_has() {
    let value = json!({"rows": [{"cells": [1]}, {"cells": [1, {"number": "x"}]}]});
    let error = RowsBatch::decode_after(&value, &styles, 4).unwrap_err();
    assert_eq!(
        error.at,
        JsonAt::Cell {
            row_index: 1,
            cell_index: 1,
            row: 6
        }
    );
}
