//! The sessions of `ops`, and the workbook each writes:
//!
//! - `ops-create.xlsx` (`ops-create.ndjson`): `create`, `addSheet` (`Sheet1`) and
//!   `save` with the dates created 2026-01-01T00:00:00Z and modified 2026-11-30T12:00:00Z:
//!   a workbook of one empty sheet `Sheet1`, which replaces the built-in
//!   sheet (its part is `xl/worksheets/sheet2.xml`), with a
//!   `docProps/core.xml`.
//! - `ops-create-font.xlsx` (`ops-create-font.ndjson`): the same with the font
//!   Yu Gothic 11 and the row height 20 as the defaults.
//! - `ops-sheets.xlsx` (`ops-sheets.ndjson`): `create` and the sheet ops
//!   (`addSheet` three times, one at position 1, `renameSheet`, `moveSheet`,
//!   `setSheetState` to hidden, `activateSheet`, `setDefinedName` for the
//!   workbook and for a sheet, `removeDefinedName`), a `style` declaration
//!   that changes nothing in the workbook, and `save` with the dates: the
//!   sheets `Hidden` (hidden), `Summary` and `Values`, and the defined name
//!   `Total`.
//! - `ops-rows.xlsx` (`ops-rows.ndjson`): `create`, `addSheet` of `Rows` and
//!   `Empty`, three `style` declarations (a bold yellow header, a number
//!   format and a date format) and, in `Rows`, a `rows` op with a typed column
//!   of each kind and a cell format on three of them (a row that leaves out its
//!   `row`, a row 30 points high, a row of an error value and of a cell format
//!   of its own, a row 10 that holds a string of 32,768 characters, which is
//!   cut by one, and a string that needs `_xHHHH_` escapes), three `cell` ops
//!   (two in a row after the rows and one after that), a `merge`, two
//!   `columnWidth` ops, a `freezePanes` and a `protectSheet` with a password
//!   whose salt is fixed, and `save` with the dates: a workbook whose sheet
//!   `Empty` has no row. `{{LONG}}` in a session stands for the string of
//!   32,768 characters.
//! - `ops-formulas.xlsx` (`ops-formulas.ndjson`): `create`, `addSheet` of
//!   `Formulas`, a `rows` op of formulas with their results (a sum, an
//!   average, a string and a boolean), a `cell` op of an array formula over
//!   `F4:F6` and a `cell` op of a formula that spills (`SEQUENCE`), which
//!   gives the workbook a metadata part, and `save` with the dates: the
//!   workbook asks Excel to calculate it when it is opened.
//! - `ops-auto-filter.xlsx` (`ops-auto-filter.ndjson`): `create`, `addSheet` of
//!   `Sales 2026` and `Plain`, a `rows` op in each, an `autoFilter` on the rows
//!   of each, a `freezePanes` of the header row of the first, a `renameSheet`
//!   of `Plain` to `Renamed` after its filter, and `save` with the dates: each
//!   sheet has filter buttons, and the workbook the hidden defined name of the
//!   range of each.
//! - `ops-add-table.xlsx` (`ops-add-table.ndjson`): `create`, `addSheet` of
//!   `Report` and `Side by side`, in `Report` an `addTable` with no `lastRow`
//!   and a `rows` op of its rows after it, in `Side by side` two `addTable`
//!   ops in one row (one of the style `TableStyleDark11` with no filter
//!   buttons and an escape in the name of a column, one with no style and a
//!   `lastRow` that leaves out the last row), a `rows` op of the rows of both
//!   and an `autoFilter` beside them, a `cell` op of a formula that names the
//!   first table (`SUM(Sales[Amount])`), a `renameSheet` of `Report`, and
//!   `save` with the dates: three tables.
//! - `ops-links.xlsx` (`ops-links.ndjson`): `create`, `addSheet` of `Links` and
//!   `My Data`, a defined name, a `style` of a blue underlined font, a `rows` op in
//!   each sheet, in `Links` seven `hyperlink` ops (to a URL with a `tooltip`, one
//!   with a `#`, one with `[ ]` and Japanese, a mail address, a cell of the other
//!   sheet from a range, a range of it and the defined name), a `renameSheet` of
//!   `My Data` after them, and `save` with the dates.
//! - `<stem>-links.<ext>` (`ops-links-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open`, and on its first worksheet (`{{SHEET}}` in the
//!   session stands for its name) a `hyperlink` op on `AA1000:AB1000` to a URL and
//!   one on `AA1001` to its `A1`, a `cell` op that writes a text in each, and
//!   `save` with the modified date.
//! - `ops-notes.xlsx` (`ops-notes.ndjson`): `create`, `addSheet` of `Notes` and
//!   `Narrow`, in `Notes` a `rows` op and six `note` ops (one of two lines, two of
//!   one cell, whose second takes the place of the first, with Japanese and an
//!   escape, one with no author, one in the last column and one in the last row),
//!   in `Narrow` a `columnWidth` of 26 narrow columns, a `note` over them and a
//!   `hyperlink` on its cell, a `renameSheet` of `Narrow`, and `save` with the
//!   dates.
//! - `<stem>-notes.<ext>` (`ops-notes-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open`, and on its first worksheet (`{{SHEET}}` in the
//!   session stands for its name) a `note` op on `A1` and one on `AA1000`, a `cell`
//!   op that writes a text in `AA1000`, and `save` with the modified date.
//! - `<stem>-table.<ext>` (`ops-table-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open`, and on its first worksheet (`{{SHEET}}` in the
//!   session stands for its name) an `addTable` in `AA1000:AB1001` whose
//!   columns are `Item` and `Amount`, a `cell` op in each cell below its header,
//!   and `save` with the modified date: the worksheet, which may have tables,
//!   gets one more.
//! - `<stem>-opened.<ext>` (`ops-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open` and `save` with the modified date
//!   2026-11-30T12:00:00Z, so the workbook is copied with only its modified
//!   date written anew (or its core properties added, when it has none).
//! - `<stem>-sheets.<ext>` (`ops-sheets-opened.ndjson`) for each workbook of
//!   the fixtures folder: `open`, `addSheet` of `Added` at position 1,
//!   `setDefinedName` of `AddedCell`, `activateSheet` of `Added` and `save`
//!   with the modified date.
//! - `<stem>-rows.<ext>` (`ops-rows-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open`, `addSheet` of `Added` at position 1, two `style`
//!   declarations and a `rows` op in `Added` with a cell format on each of two
//!   columns and a row 24 points high, and `save` with the modified date: the
//!   styles part of the workbook is written again with the cell formats the
//!   rows use.
//! - `<stem>-formulas.<ext>` (`ops-formulas-opened.ndjson`) for each workbook
//!   of the fixtures folder: `open` with Excel 2024 in `targets` and LibreOffice
//!   24.8 in `bestEffort`, `addSheet` of `Formulas` at position 1, a `rows` op
//!   of two rows of numbers with formulas (with their results, which the
//!   targets drop), a `cell` op of a formula that spills, a `cell` op of an
//!   array formula, and `save` with the modified date: the workbook asks to be
//!   calculated when it is opened, the cached values of the formulas of its
//!   worksheets are removed, its `Application` in `docProps/app.xml` is
//!   `xlsx-graft` (so that an application that uses the cached values of a
//!   workbook Excel wrote calculates the formulas instead), and a workbook
//!   that had no metadata part is given one.
//!
//! - `<stem>-layout.<ext>` (`ops-layout-opened.ndjson`) for each workbook of
//!   the fixtures folder: `open`, and on its first worksheet (`{{SHEET}}` in
//!   the session stands for its name) a `merge` of `AA1000:AB1001` and of
//!   `AD1000:AE1001` that an `unmerge` removes, a `columnWidth` of `B:D`
//!   and a `columnWidth` of `C` that is `null`, a `rowHeight` of rows 1 and 500
//!   and a `rowHeight` of row 2 that is `null`, a `freezePanes`, a
//!   `protectSheet` with a password whose salt is fixed, and `save` with the
//!   modified date. No workbook of the folder has a cell, a merged range or a
//!   table at those ranges.
//! - `<stem>-cells.<ext>` (`ops-cells-opened.ndjson`) for each workbook of the
//!   fixtures folder: `open`, two `style` declarations (`Bold` and a yellow
//!   `Shaded`), and on its first worksheet (`{{SHEET}}` in the session stands
//!   for its name) a `cell` op of a `style` alone on each cell of `A1:C3` (one
//!   op for each, with no value: a cell there may be in a formula or a table
//!   header), and in `AA2000` to `AF2000` a `cell` op of a value (`AA2000`), of
//!   a value with a style (`AB2000`), of two styles one after the other
//!   (`AC2000`), of a string with a style that replaces the format (`AD2000`),
//!   of `null` (`AE2000`) and of a formula (`AF2000`), and `save` with the
//!   modified date: the cells are written with the cell formats laid over those
//!   the workbook has, and the workbook asks to be calculated when it is
//!   opened. No workbook of the folder has a cell in `AA2000` to `AF2000`.
//! - `<stem>-append.<ext>` (`ops-append-opened.ndjson`) for each workbook of
//!   the fixtures folder: `open`, and on its first worksheet (`{{SHEET}}` in
//!   the session stands for its name) a `cell` op in `AA1000` and one in
//!   `AB1001`, a `merge` of `AA1000:AB1001` that clears the values it hides
//!   (the value of `AB1001`), two `appendRows` ops whose rows leave out `row`
//!   (the second with a row 24 points high), and `save` with the modified
//!   date: the rows are written after the last row the sheet has (row 1001 or
//!   a later one), and the workbook asks to be calculated when it is opened.
//! - `chart-replace.xlsx` (`ops-replace-opened.ndjson`): `chart.xlsx` with
//!   `open`, a `replaceRows` op of four rows on its first worksheet (rows 1
//!   to 4: one 24 points high, one with a `null` cell) and `save` with
//!   the modified date: the rows of the sheet are replaced, and the chart
//!   that reads them is kept.
//! - `pivot-ops.xlsx` (`ops-pivot-opened.ndjson`): `pivot.xlsx` with `open`, a
//!   `style` declaration (`Shaded`, yellow), the numbers 200, 300, 500 and 100
//!   in `B2` to `B5` of its sheet `Data` (the body of its table, which the
//!   cache of the pivot table reads), a `cell` op of a `style` alone on `B1` (a
//!   header cell of the table; the op writes no value to it) and `save` with
//!   the modified date: the pivot cache definition is set to refresh when the
//!   workbook is opened, so the pivot table adds up the new numbers.
//! - `pivot-follow.xlsx` (`ops-follow-opened.ndjson`): `pivot.xlsx` with `open`,
//!   an `appendRows` op of two rows in its sheet `Data`, right under its table,
//!   and `save` with the modified date: the table, `A1:C5`, covers the rows
//!   (`A1:C7`), and the pivot table that reads it adds them up when the workbook
//!   is opened.
//! - `pivot-reorder.xlsx` (`ops-reorder-opened.ndjson`): `pivot.xlsx` with
//!   `open`, a `replaceRows` op of its sheet `Data` with the names of the columns
//!   of its table in another order (`Price`, `Item`, `Qty`) and two rows, and
//!   `save` with the modified date: the table shrinks to `A1:C3`, its columns are
//!   in the order of the header with the ids they had, and the pivot table that
//!   reads it adds up the new rows when the workbook is opened.

/// The workbooks made by `create`, and the session each is written by.
pub(super) const CREATED: [(&str, &str); 9] = [
    ("ops-create.xlsx", include_str!("ops-create.ndjson")),
    (
        "ops-create-font.xlsx",
        include_str!("ops-create-font.ndjson"),
    ),
    ("ops-sheets.xlsx", include_str!("ops-sheets.ndjson")),
    ("ops-rows.xlsx", include_str!("ops-rows.ndjson")),
    ("ops-formulas.xlsx", include_str!("ops-formulas.ndjson")),
    (
        "ops-auto-filter.xlsx",
        include_str!("ops-auto-filter.ndjson"),
    ),
    ("ops-add-table.xlsx", include_str!("ops-add-table.ndjson")),
    ("ops-links.xlsx", include_str!("ops-links.ndjson")),
    ("ops-notes.xlsx", include_str!("ops-notes.ndjson")),
];

/// The sessions that open a workbook, and the suffix of the name each writes
/// it under: one that saves it with a new modified date, one that adds a
/// sheet and a defined name first, one that adds a sheet with rows, one
/// that changes the layout of its first worksheet, one that adds a sheet
/// of formulas for targets that include an application other than Excel, one
/// that writes cells and cell formats on its first worksheet, one
/// that clears merged values and appends rows on its first worksheet, one
/// that adds a table to its first worksheet, one that adds links to it, and one
/// that adds notes to it.
pub(super) const OPENED: [(&str, &str); 10] = [
    ("opened", include_str!("ops-opened.ndjson")),
    ("sheets", include_str!("ops-sheets-opened.ndjson")),
    ("rows", include_str!("ops-rows-opened.ndjson")),
    ("layout", include_str!("ops-layout-opened.ndjson")),
    ("formulas", include_str!("ops-formulas-opened.ndjson")),
    ("cells", include_str!("ops-cells-opened.ndjson")),
    ("append", include_str!("ops-append-opened.ndjson")),
    ("table", include_str!("ops-table-opened.ndjson")),
    ("links", include_str!("ops-links-opened.ndjson")),
    ("notes", include_str!("ops-notes-opened.ndjson")),
];

/// The workbooks of the fixtures folder that one session opens, each with the
/// workbook written from it and the session that writes it: the chart
/// workbook, whose first worksheet's rows `replaceRows` replaces, and the
/// pivot workbook, whose table body is written, whose table follows the rows
/// appended under it, and whose table is given other rows; its pivot cache is set
/// to refresh in each.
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
        "pivot-follow.xlsx",
        include_str!("ops-follow-opened.ndjson"),
    ),
    (
        "pivot.xlsx",
        "pivot-reorder.xlsx",
        include_str!("ops-reorder-opened.ndjson"),
    ),
];
