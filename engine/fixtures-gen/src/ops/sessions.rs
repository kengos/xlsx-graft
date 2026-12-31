//! The sessions `ops` runs, each the NDJSON of a file of this folder: `ops.rs`
//! says what each writes.

/// The workbooks made by `create`, and the session each is written by.
pub(super) const CREATED: [(&str, &str); 7] = [
    ("ops-create.xlsx", include_str!("ops-create.ndjson")),
    (
        "ops-create-font.xlsx",
        include_str!("ops-create-font.ndjson"),
    ),
    ("ops-sheets.xlsx", include_str!("ops-sheets.ndjson")),
    ("ops-rows.xlsx", include_str!("ops-rows.ndjson")),
    ("ops-formulas.xlsx", include_str!("ops-formulas.ndjson")),
    ("ops-filter.xlsx", include_str!("ops-filter.ndjson")),
    ("ops-tables.xlsx", include_str!("ops-tables.ndjson")),
];

/// The sessions that open a workbook, and the suffix of the name each writes
/// it under: one that saves it with a new modified date, one that adds a
/// sheet and a defined name first, one that adds a sheet with rows, one
/// that changes the layout of its first worksheet, one that adds a sheet
/// of formulas for targets that include an application other than Excel, one
/// that writes cells and cell formats on its first worksheet, and one
/// that clears merged values and appends rows on its first worksheet.
pub(super) const OPENED: [(&str, &str); 7] = [
    ("opened", include_str!("ops-opened.ndjson")),
    ("sheets", include_str!("ops-sheets-opened.ndjson")),
    ("rows", include_str!("ops-rows-opened.ndjson")),
    ("layout", include_str!("ops-layout-opened.ndjson")),
    ("formulas", include_str!("ops-formulas-opened.ndjson")),
    ("cells", include_str!("ops-cells-opened.ndjson")),
    ("append", include_str!("ops-append-opened.ndjson")),
];

/// The workbooks of the fixtures folder that one session opens, each with the
/// workbook written from it and the session that writes it: the chart
/// workbook, whose first worksheet's rows `replaceRows` replaces, and the
/// pivot workbook, whose table body is written, whose table gets more rows and
/// whose table gets other rows; its pivot cache is set to refresh.
pub(super) const SINGLE: [(&str, &str, &str); 4] = [
    (
        "chart.xlsx",
        "chart-replace.xlsx",
        include_str!("ops-replace-opened.ndjson"),
    ),
    (
        "pivot.xlsx",
        "pivot-ops.xlsx",
        include_str!("ops-pivot-opened.ndjson"),
    ),
    (
        "pivot.xlsx",
        "table-follows-append.xlsx",
        include_str!("ops-table-append-opened.ndjson"),
    ),
    (
        "pivot.xlsx",
        "table-follows-replace.xlsx",
        include_str!("ops-table-replace-opened.ndjson"),
    ),
];
