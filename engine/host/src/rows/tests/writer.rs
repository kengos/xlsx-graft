//! The rows of a batch pushed into a `RowsWriter`.

use super::{decoded, styles};
use crate::rows::RowsBatch;
use serde_json::json;
use xlsx_graft_cell::DateSystem;
use xlsx_graft_spool::MemorySpools;
use xlsx_graft_write::{RowsWriter, WriteError};

#[test]
fn the_rows_of_a_batch_are_written_as_the_sheet_data_of_those_cells() {
    let value = json!({
        "columns": [{"type": "date", "style": "date1"}, {"type": "number"}, {}],
        "rows": [
            {"row": 2, "cells": ["2024-01-01", 12.5, "a"]},
            {"row": 3, "cells": [{"error": "#N/A"}, null, {"string": "007", "style": "text1"}]},
        ],
    });
    let batch = decoded(&value);
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    for row in batch.rows() {
        writer.push(&row).unwrap();
    }
    let mut rows = writer.finish().unwrap();
    let mut xml = Vec::new();
    rows.write_sheet_data(&mut xml).unwrap();
    assert_eq!(
        String::from_utf8(xml).unwrap(),
        concat!(
            r#"<row r="2"><c r="A2" s="1"><v>45292</v></c><c r="B2"><v>12.5</v></c>"#,
            r#"<c r="C2" t="inlineStr"><is><t>a</t></is></c></row>"#,
            r#"<row r="3"><c r="A3" s="1" t="e"><v>#N/A</v></c>"#,
            r#"<c r="C3" s="2" t="inlineStr"><is><t>007</t></is></c></row>"#,
        )
    );
}

#[test]
fn a_row_out_of_order_is_decoded_and_refused_by_the_writer() {
    let value = json!({"rows": [
        {"row": 4, "cells": [1]},
        {"row": 4, "cells": [1]},
    ]});
    let batch = RowsBatch::decode(&value, &styles).unwrap();
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    let rows: Vec<_> = batch.rows().collect();
    writer.push(&rows[0]).unwrap();
    assert!(matches!(
        writer.push(&rows[1]),
        Err(WriteError::RowOutOfOrder { row: 4, last: 4 })
    ));
}

#[test]
fn a_date_and_an_elapsed_time_without_a_serial_date_time_are_decoded_and_refused_by_the_writer() {
    let value = json!({"columns": [{"type": "date"}, {"type": "duration"}], "rows": [
        {"row": 1, "cells": ["0001-01-01"]},
        {"row": 2, "cells": [null, "99999999:00"]},
    ]});
    let batch = decoded(&value);
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    for row in batch.rows() {
        assert!(matches!(
            writer.push(&row),
            Err(WriteError::CellRefused { .. })
        ));
    }
}

#[test]
fn a_height_is_written_on_the_row_and_a_row_with_only_a_height_is_written() {
    let value = json!({"rows": [
        {"height": 20, "cells": [1]},
        {"height": 0, "cells": []},
        {"cells": [2]},
    ]});
    let batch = decoded(&value);
    let mut spools = MemorySpools;
    let mut writer = RowsWriter::new(&mut spools, u64::MAX, DateSystem::Base1900);
    for row in batch.rows() {
        writer.push(&row).unwrap();
    }
    let mut rows = writer.finish().unwrap();
    let mut xml = Vec::new();
    rows.write_sheet_data(&mut xml).unwrap();
    assert_eq!(
        String::from_utf8(xml).unwrap(),
        concat!(
            r#"<row r="1" ht="20" customHeight="1"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="2" ht="0" customHeight="1"/>"#,
            r#"<row r="3"><c r="A3"><v>2</v></c></row>"#,
        )
    );
}
