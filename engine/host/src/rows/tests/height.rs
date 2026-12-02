//! A row's `height`: read as a number from 0 to 409 into `Row::height`, and
//! what is refused (a number out of range, or not a number) and where it is
//! checked among the row's other keys.

use super::{decoded, reason, refused};
use crate::rows::{JsonAt, RowsJsonReason};
use serde_json::json;

#[test]
fn a_height_from_0_to_409_is_read_and_a_row_without_one_has_none() {
    let value = json!({"rows": [
        {"row": 1, "cells": [1]},
        {"row": 2, "height": 0, "cells": [1]},
        {"row": 3, "height": 409, "cells": []},
        {"row": 4, "height": 12.5, "cells": []},
        {"row": 5, "height": 20.0, "cells": [1]},
        {"row": 6, "height": 1e2, "cells": [1]},
        {"row": 7, "cells": [1]},
    ]});
    let batch = decoded(&value);
    let heights: Vec<_> = batch.rows().map(|row| row.height).collect();
    assert_eq!(
        heights,
        [
            None,
            Some(0.0),
            Some(409.0),
            Some(12.5),
            Some(20.0),
            Some(100.0),
            None
        ]
    );
}

#[test]
fn a_height_that_is_not_a_number_from_0_to_409_is_refused_at_its_row() {
    for height in [
        json!(-1),
        json!(-0.5),
        json!(409.5),
        json!(410),
        json!(1e300),
        json!(u64::MAX),
        json!("20"),
        json!(null),
        json!(true),
        json!([20]),
        json!({"height": 20}),
    ] {
        let value = json!({"rows": [
            {"row": 1, "cells": []},
            {"row": 2, "height": height, "cells": [1]},
        ]});
        let error = refused(&value);
        assert_eq!(
            (error.at, error.reason),
            (JsonAt::Row { index: 1 }, RowsJsonReason::RowHeight),
            "{height}"
        );
    }
}

#[test]
fn the_height_is_checked_after_the_row_number_and_before_the_cells() {
    let value = json!({"rows": [{"row": 0, "height": 999, "cells": []}]});
    assert_eq!(reason(&value), RowsJsonReason::RowNumber);
    let value = json!({"rows": [{"row": 1, "height": 999}]});
    assert_eq!(reason(&value), RowsJsonReason::RowHeight);
    let value = json!({"rows": [{"row": 1, "height": 999, "cells": 5}]});
    assert_eq!(reason(&value), RowsJsonReason::RowHeight);
    let value = json!({"rows": [{"row": 1, "height": 10, "cells": 5}]});
    assert_eq!(reason(&value), RowsJsonReason::NotArray);
    let value = json!({"rows": [{"height": 999, "cells": []}]});
    assert_eq!(reason(&value), RowsJsonReason::RowHeight);
}
