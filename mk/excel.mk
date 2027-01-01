# excel — opening workbooks in Excel for Mac (scripts/excel-check)
#
# Not a gate: it runs on the host, not in Docker, only on macOS with Microsoft
# Excel installed, so it is not part of `make verify` and CI never runs it. It
# prints the script's JSON instead of a PASS/FAIL line. make exits 0 when the
# script exits 0 (every workbook opened and closed and every range was read)
# and 2 otherwise; make's "Error N" line gives the script's status, 1 when
# the JSON gives an error for a workbook and 2 when the script cannot run on
# this machine.
# scripts/excel-check says what the JSON holds and which macOS permissions it
# needs.
#
#   F      the .xlsx files to open, separated by spaces. The paths are split
#          at spaces and each path is expanded as a shell glob, such as
#          F='fixtures/generated/cells/*.xlsx'; a path that matches no file
#          is passed to the script as is, and scripts/excel-check reports
#          "no such file" for that path. Run python3 -I scripts/excel-check
#          directly for a path that contains a space, or a `*`, `?` or `[`
#          as a character rather than as a pattern
#   CELLS  one range whose displayed text is read from every workbook, such
#          as Sheet1!A1:C3 or 'a b'!A1; run the script directly to read more
#          than one range
#   ROWS   one sheet and row numbers, such as 'Sheet1!1,2,3,100', whose
#          height in points (Excel's `row height`) is read from every
#          workbook; run the script directly to read more than one spec
#   OUT    a file to write the JSON to instead of standard output
#
# F, CELLS, ROWS and OUT are passed to the recipe as the environment variables
# EXCEL_CHECK_F, EXCEL_CHECK_CELLS, EXCEL_CHECK_ROWS and EXCEL_CHECK_OUT,
# unexpanded by make
# ($(value ...)), so a quote or a `$` in them needs no escaping. F is defined
# (empty) in mk/engine.mk, which uses it for engine:test.

CELLS :=
ROWS :=
OUT :=

.PHONY: excel\:check

excel\:check: export EXCEL_CHECK_F = $(value F)
excel\:check: export EXCEL_CHECK_CELLS = $(value CELLS)
excel\:check: export EXCEL_CHECK_ROWS = $(value ROWS)
excel\:check: export EXCEL_CHECK_OUT = $(value OUT)
excel\:check: ## Open F='<xlsx>...' in Excel for Mac and print the dialogs, CELLS='Sheet1!A1:C3' and the row heights of ROWS='Sheet1!1,2,3,100' as JSON (OUT=<file>; macOS only, not in verify)
	@set -- $$EXCEL_CHECK_F; \
	if [ $$# -eq 0 ]; then \
		echo "usage: make excel:check F='<xlsx>...' [CELLS='Sheet1!A1:C3'] [ROWS='Sheet1!1,2,3,100'] [OUT=<file>]" >&2; \
		exit 2; \
	fi; \
	set -- -- "$$@"; \
	if [ -n "$$EXCEL_CHECK_CELLS" ]; then set -- --cells="$$EXCEL_CHECK_CELLS" "$$@"; fi; \
	if [ -n "$$EXCEL_CHECK_ROWS" ]; then set -- --rows="$$EXCEL_CHECK_ROWS" "$$@"; fi; \
	if [ -n "$$EXCEL_CHECK_OUT" ]; then set -- --out="$$EXCEL_CHECK_OUT" "$$@"; fi; \
	exec python3 -I scripts/excel-check "$$@"

# excel:save-formulas — Excel for Mac sets the formulas of FORMULAS in a new
# workbook (the `formula2` of each cell, Excel's dynamic-array form) and saves
# it as .xlsx; the target then prints the <f> of each cell in the saved
# xl/worksheets/sheet1.xml as JSON (scripts/excel-formulas, which says what the JSON holds), to see how
# Excel writes each function (its _xlfn. prefix, its t and ref attributes).
# Not a gate and not a member of `make verify`: it runs on the host, only on
# macOS with Microsoft Excel installed, and CI never runs it. make exits 0 when
# every cell has an <f>, and 2 otherwise (make's "Error N" line gives the
# script's status: 1 when a cell has none, a formula could not be set, the save
# failed, the saved file could not be read or the script could not close its
# own workbook, 2 when the script cannot run: FORMULAS unreadable or with a
# line of the wrong form, not macOS, no Excel, Excel not answering, the new
# workbook not told from the others, or the Automation permission for Excel
# not given).
#
#   FORMULAS  a UTF-8 text file with a line `<cell> <formula>` for each formula
#             (`A1 =SEQUENCE(1,3)`); a blank line and a line that starts
#             with # are skipped
#   OUT       a file to write the JSON to instead of standard output
#
# FORMULAS and OUT are passed to the recipe as the environment variables
# EXCEL_FORMULAS_FILE and EXCEL_FORMULAS_OUT, unexpanded by make ($(value ...)).

FORMULAS :=

.PHONY: excel\:save-formulas

excel\:save-formulas: export EXCEL_FORMULAS_FILE = $(value FORMULAS)
excel\:save-formulas: export EXCEL_FORMULAS_OUT = $(value OUT)
excel\:save-formulas: ## Have Excel for Mac save FORMULAS=<file> (lines `A1 =FORMULA`) in a new workbook and print the saved <f> of each cell as JSON (OUT=<file>; macOS only, not in verify)
	@if [ -z "$$EXCEL_FORMULAS_FILE" ]; then \
		echo "usage: make excel:save-formulas FORMULAS=<file> [OUT=<file>]" >&2; \
		exit 2; \
	fi; \
	set -- -- "$$EXCEL_FORMULAS_FILE"; \
	if [ -n "$$EXCEL_FORMULAS_OUT" ]; then set -- --out="$$EXCEL_FORMULAS_OUT" "$$@"; fi; \
	exec python3 -I scripts/excel-formulas "$$@"

# fixtures:scrub — removes from each workbook in F the account's name and the
# local paths Excel for Mac saves in it, in place (scripts/fixtures-scrub),
# before it goes into fixtures/. The paths in F are not expanded as a shell
# glob (set -f): scripts/fixtures-scrub rewrites each file in place, and a
# pattern could rewrite a file the caller did not name.
# Runs on the host with python3, not in Docker; it is not a gate.
# scripts/check-fixtures.sh, run by engine:budget, fails when a field it
# empties or removes still holds a value in a workbook in fixtures/.

.PHONY: fixtures\:scrub

fixtures\:scrub: export FIXTURES_SCRUB_F = $(value F)
fixtures\:scrub: ## Remove the account and organization names and the paths Excel saves from F='<xlsx>...', in place (before adding them to fixtures/)
	@set -f; set -- $$FIXTURES_SCRUB_F; \
	if [ $$# -eq 0 ]; then \
		echo "usage: make fixtures:scrub F='<xlsx>...'" >&2; \
		exit 2; \
	fi; \
	exec python3 -I scripts/fixtures-scrub "$$@"

# fixtures:generate — writes into fixtures/generated/, which git ignores
# (.gitignore), workbooks too large to commit, for the reader's benchmarks
# (`make bench:compare`, `make bench:cli`, bench/ruby/) and, later, tests on
# large workbooks: rows-100000.xlsx, rows-1000000.xlsx, shared-100000.xlsx and
# shared-1000000.xlsx, a header row and that many data rows each (a rows
# book has its strings in its cells; a shared book has strings all
# different, in the shared strings table), written by rust_xlsxwriter
# (engine/fixtures-gen, whose write_rows_book and write_shared_book say
# what a workbook holds). Runs in the toolchain image like the engine's
# gates, but is not a gate: it prints the release build's output and the
# path of each workbook written, and proves nothing. A workbook already
# there under the same name is replaced.
# scripts/check-fixtures.sh skips fixtures/generated/ and fails when git
# tracks a file in it.

.PHONY: fixtures\:generate

fixtures\:generate: ## Write the large workbooks (rows and shared strings, 100,000 and 1,000,000 rows each) into fixtures/generated/ (gitignored) with engine/fixtures-gen
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- fixtures/generated'

# fixtures:repack — writes each workbook of fixtures/ again with the engine's
# writer (engine/write's PackageEdit) into fixtures/generated/repacked/, which
# git ignores, for `make excel:check` to open on a Mac and show that Excel
# accepts what the writer makes: <name>, its package edited by nothing
# (every entry copied as it is, the zip laid out again), and <stem>-app.<ext>,
# with the text of the Application element of docProps/app.xml replaced (one
# part rewritten, the others copied). A workbook with no docProps/app.xml
# gives the first only. Runs in the toolchain image like fixtures:generate,
# and is not a gate and not a member of verify: it prints the release
# build's output and the path of each workbook written, and proves nothing.
# A workbook already there under the same name is replaced.

.PHONY: fixtures\:repack

fixtures\:repack: ## Write each workbook of fixtures/ again with the engine's writer (as it is, and with the Application in docProps/app.xml rewritten) into fixtures/generated/repacked/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- repack fixtures fixtures/generated/repacked'

# fixtures:cells — writes three workbooks of cell values with the engine's
# cell writer (engine/cell's write_cell and SharedStringsWriter, in zips from
# engine/write) into fixtures/generated/cells/, which git ignores:
# cells-1900.xlsx (the 1900 date system that counts 1900-02-29),
# cells-1900-strict.xlsx (conformance="strict", the standard's 1900) and
# cells-1904.xlsx (date1904="1"). Each has a row for each kind of value, a
# description in column A and the value in column B: strings that need _xHHHH_
# escapes or are cut at 32,767 UTF-16 code units, numbers at their limits,
# booleans, error values, dates, times, date-times and elapsed times, and
# shared strings; a value the cell writer refuses is the text "refused: <why>".
# On a Mac, make excel:check F='fixtures/generated/cells/*.xlsx' tells
# whether Excel opens them without a repair. Runs in the toolchain image like
# fixtures:repack, and is not a gate and not a member of verify: it prints the
# release build's output and the path of each workbook written, and proves
# nothing. A workbook already there under the same name is replaced.

.PHONY: fixtures\:cells

fixtures\:cells: ## Write three workbooks of cell values with the engine's cell writer into fixtures/generated/cells/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- cells fixtures/generated/cells'

# fixtures:styles — writes each workbook of fixtures/ again with a cell format
# of the engine's style crate (engine/style's StylesEdit) on each of the cells
# A1 to A18 of its first worksheet, into fixtures/generated/styles/, which git
# ignores, for `make excel:check` to open on a Mac and show that Excel accepts
# the styles part StylesEdit writes and shows each format as it is meant to be
# shown: bold, italic, underline, colours, fonts, fills, borders, number
# formats (dates, times, elapsed time, thousands, percent), alignment and
# protection, in the order engine/fixtures-gen's src/styles/catalog.rs lists.
# A cell column A already has keeps its value and gets the format; a row
# without one gets a cell with a value that shows the format (the number
# 45292.75 for a number format, a string that names the format otherwise),
# and has its spans attribute removed; a row the sheet lacks is added. The
# dimension is not changed, so a cell added outside it is a thing to look for
# when Excel repairs a workbook. A workbook with no worksheet or no styles part gives
# nothing (a workbook whose sheets are all chartsheets, say); one whose
# package cannot be read, or whose workbook.xml is not XML or is not allowed
# by the schema (a <sheets> with no <sheet>, say), or which has two styles
# relationships to different parts, is refused. Runs in the
# toolchain image like fixtures:generate, and is not a gate and not a member
# of verify: it prints the release build's output and the path of each
# workbook written, and proves nothing. A workbook already there under the
# same name is replaced.

.PHONY: fixtures\:styles

fixtures\:styles: ## Write each workbook of fixtures/ again with a cell format on each of A1 to A18 of its first worksheet into fixtures/generated/styles/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- styles fixtures fixtures/generated/styles'

# fixtures:structure — writes each workbook of fixtures/ twice with the
# engine's structure edit (engine/write's StructureEdit) into
# fixtures/generated/structure/, which git ignores, for `make excel:check` to
# open on a Mac and show that Excel accepts the sheets and the formulas the
# edit writes: <stem>-rename.<ext>, its first sheet renamed to `Graft 名前 1`,
# a sheet `Graft added` added at position 0, its last sheet moved to position
# 1 and the workbook's defined name graft_name set to 'Graft 名前 1'!$A$1;
# and <stem>-delete.<ext>, a sheet `Graft added` added after the last sheet
# and the first sheet deleted. The formulas of the other parts (the sheets',
# the charts', the tables', the pivot caches') follow the rename and the
# delete as the edit rewrites them. The extension is the workbook's own, so
# macro.xlsm and python-in-excel.xlsm give .xlsm files. Standard output has
# the path of each workbook written and a line for each reference the edit
# kept as it was (a StructureReport); a workbook, or one of its two variants,
# the edit refuses or cannot read is skipped, with `skipped`, its path and why
# on a line, and the others are written. Runs in the toolchain image like
# fixtures:styles, and is not a gate and not a member of verify: it prints the
# release build's output, and proves nothing. A workbook already there under
# the same name is replaced.

.PHONY: fixtures\:structure

fixtures\:structure: ## Write each workbook of fixtures/ with a sheet renamed, added and moved, and with the first sheet deleted, into fixtures/generated/structure/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- structure fixtures fixtures/generated/structure'

# fixtures:layout — writes each workbook of fixtures/ again with the layout of
# its first sheet and the visibility of its sheets edited by the engine
# (engine/write's SheetEdit and StructureEdit) into
# fixtures/generated/layout/, which git ignores, for `make excel:check` to
# open on a Mac and show that Excel accepts what the edits write. On the first
# sheet, when it is a worksheet: cells AA1000:AB1001 merged (AD2000:AE2001 for
# a sheet that has a merged range or a table over a cell of AA1000:AB1001),
# columns B to D 20 wide and F 30 wide (a `col` of the sheet that covers them is
# cut), row
# 1 30 points high and row 500 24 points high (a row the sheet lacks is
# written), the first row and the first column frozen, and the sheet
# protected with the password `xlsx-graft` (SHA-512, the salt bytes 0 to 15,
# spin count 100000, the default permissions). In the workbook: with two
# sheets or more the last sheet is the active one, with three or more the
# second is hidden, with four or more the third is very hidden. The name and
# the extension are the workbook's own, so macro.xlsm and python-in-excel.xlsm
# give .xlsm files. Standard output has the path of each workbook written and
# an indented line for each edit the engine refused and so was not made (or a
# merge made at the second range); a workbook the engine refuses or cannot
# read is skipped, with `skipped`, its path and why on a line, and the others
# are written. Runs in the toolchain image like fixtures:structure, and is not
# a gate and not a member of verify: it prints the release build's output, and
# proves nothing. A workbook already there under the same name is replaced.

.PHONY: fixtures\:layout

fixtures\:layout: ## Write each workbook of fixtures/ with its first sheet's cells merged, columns and rows sized, panes frozen and sheet protected, and its sheets made active, hidden and very hidden, into fixtures/generated/layout/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- layout fixtures fixtures/generated/layout'

# fixtures:blank — writes six workbooks made from the engine's built-in
# blank workbook (engine/write's `blank` module) into fixtures/generated/blank/,
# which git ignores, for `make excel:check` to open on a Mac and show that
# Excel accepts them: blank.xlsx, the built-in workbook as it is (one empty
# sheet `Sheet1`, Calibri 11, defaultRowHeight 15); blank-created.xlsx, the
# create procedure of that module on it (a first sheet `Sheet1`, the name of
# the built-in sheet, with a header row and rows of a string, a number and a
# boolean, then a second sheet `Data`); blank-font.xlsx, the same with the
# font Yu Gothic 11 alone (no sheetFormatPr, so Excel computes the row height
# from the font); blank-row-height.xlsx, the same with Yu Gothic 11 and the row
# height 20 (defaultRowHeight 20 with customHeight); blank-styled.xlsx, the
# create procedure with the built-in styles part removed and a styles part
# of engine/style's `StylesEdit::blank` added as xl/styles2.xml (one cell
# format: bold, a solid fill, 0.00, which the cells of rows 3 and 4 of the
# first sheet use) and a docProps/core.xml of the dates created
# 2026-01-01T00:00:00Z and modified 2026-11-28T12:34:56Z; and
# blank-modified.xlsx, blank-styled.xlsx opened again with its modified date
# written anew as 2026-12-01T00:00:00Z (its created date stays). Runs in the
# toolchain image like fixtures:layout, and is not a gate and not a member of
# verify: it prints the release build's output and the path of each workbook
# written, and proves nothing. A workbook already there under the same name
# is replaced.

.PHONY: fixtures\:blank

fixtures\:blank: ## Write the built-in blank workbook and five workbooks made from it (fonts, row heights, a styles part of its own, core properties dates) into fixtures/generated/blank/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- blank fixtures/generated/blank'

# fixtures:ops — writes workbooks into fixtures/generated/ops/, which git
# ignores, with the write sessions of engine/host (`write_path`), for
# `make excel:check` to open on a Mac and show that Excel accepts what a
# session writes. The ops of each session are NDJSON in
# engine/fixtures-gen/src/ops/: ops-create.xlsx (`create`, `addSheet` Sheet1
# and `save` with the dates created 2026-01-01T00:00:00Z and modified
# 2026-11-30T12:00:00Z: a workbook of one empty sheet with a
# docProps/core.xml), ops-create-font.xlsx (the
# same with the font Yu Gothic 11 and the row height 20) and, for each
# workbook of fixtures/, <stem>-opened.<ext> (`open` and `save` with the
# modified date 2026-11-30T12:00:00Z: the workbook with only its modified date
# written anew, or core properties added when it has none) and
# <stem>-sheets.<ext> (`open`, `addSheet` at position 1, `setDefinedName`,
# `activateSheet` and `save`), <stem>-rows.<ext> (`open`, `addSheet` at
# position 1, two `style` declarations, a `rows` op that uses them and `save`),
# <stem>-layout.<ext> (`open`, then on its first worksheet `merge`, `unmerge`,
# `columnWidth`, `rowHeight`, `freezePanes` and `protectSheet` ops, and `save`),
# <stem>-cells.<ext> (`open`, two `style` declarations, then on its first
# worksheet `cell` ops: a style alone on each of A1:C3, and in AA2000 to AF2000
# a value, a value with a style, two styles on one cell, a replaced format,
# `null` and a formula, and `save`), <stem>-append.<ext> (`open`, `cell` ops in
# AA1000 and AB1001, a `merge` of AA1000:AB1001 that clears values, two
# `appendRows` ops and `save`), chart-replace.xlsx (chart.xlsx: `open`, a
# `replaceRows` op on its first worksheet and `save`), pivot-ops.xlsx
# (pivot.xlsx: `open`, `cell` ops of numbers in B2 to B5 of its sheet Data, the
# body of its table, and of a style alone on B1, a header cell, and `save`; the
# pivot cache that reads the table is set to refresh on load),
# pivot-follow.xlsx (pivot.xlsx: `open`, an `appendRows` op under that table,
# which covers the rows, and `save`), pivot-reorder.xlsx (pivot.xlsx: `open`, a
# `replaceRows` op with the columns of that table in another order, and `save`),
# ops-sheets.xlsx
# (`create`, the sheet ops and a `style` declaration, with created and modified
# dates), ops-auto-filter.xlsx (`create`, two sheets of rows with an
# `autoFilter` on each, one of them renamed after it, and `save`),
# ops-add-table.xlsx (`create`, an `addTable` whose rows are written after it,
# two `addTable` ops side by side on a second sheet, with other styles and a
# `lastRow`, a formula that names the first table, and `save`),
# ops-links.xlsx (`create`, two sheets, `hyperlink` ops to URLs, to cells of the
# second sheet, which is renamed after them, and to a defined name, and `save`),
# ops-notes.xlsx (`create`, two sheets, `note` ops on each, the second of narrow
# columns, and `save`),
# <stem>-table.<ext> (`open`, an `addTable` in AA1000:AB1001 of its first
# worksheet, the cells below its header and `save`), <stem>-links.<ext> (`open`,
# two `hyperlink` ops on its first worksheet and `save`), <stem>-notes.<ext>
# (`open`, two `note` ops on its first worksheet and `save`) and
# ops-rows.xlsx (`create`, two sheets, three styles, and `rows`,
# `cell`, `merge`, `columnWidth`, `freezePanes` and `protectSheet` ops on one
# of them). Runs in the toolchain image like fixtures:blank, and is not a gate
# and not a member of verify: it prints the release build's output and the
# path of each workbook written, and checks nothing. A workbook already there is
# replaced.

.PHONY: fixtures\:ops

fixtures\:ops: ## Write the workbooks of the write sessions of engine/host (a created workbook, one with a font and a row height, one with sheets, one with rows, cells and a layout, and each workbook of fixtures/ opened and saved with a new modified date, opened with a sheet added, opened with a sheet of rows added, opened with the layout of its first worksheet changed, opened with cells and cell formats written on its first worksheet, opened with merged values cleared and rows appended to its first worksheet, opened with a table added to its first worksheet, opened with links added to its first worksheet, opened with notes added to its first worksheet, and chart.xlsx with the rows of its first worksheet replaced) into fixtures/generated/ops/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- ops fixtures fixtures/generated/ops'

# fixtures:rows — writes two workbooks into fixtures/generated/rows/, which git
# ignores, for `make excel:check` to open on a Mac and show that Excel accepts
# the rows the engine writes. rows-added.xlsx is made from the engine's
# built-in blank workbook (engine/write's `blank` module) by the create
# procedure of that module, and shows that Excel accepts a sheet written by
# engine/write's NewWorksheet. Its first sheet `Rows` has 5,000 rows
# streamed with a RowsWriter whose rows go to scratch files past 64 KiB:
# strings that need _xHHHH_ escapes, a line break or are cut at 32,767 UTF-16
# code units, integers, decimals, negative and large numbers, booleans, error
# values, dates, times, date-times and elapsed times (with cell formats added
# by engine/style's StylesEdit) and a cell with a format and no value; also the
# sheetFormatPr of the defaults, column widths, the first row frozen, the
# merged cells AA1:AB2 and a protection with no password, and a dimension of
# A1:N5000, and every 500th row 30 points high. Its second sheet `Empty` has no
# rows (dimension A1). rows-replaced.xlsx is fixtures/chart.xlsx (a column chart
# over A1:B4 of its sheet, no formula, calcChain or table) with the rows of its
# first sheet replaced by engine/write's SheetEdit::replace_rows with the same
# 5,000 rows and a last row 5,002 that has a height of 40 points and no cell,
# with the widths of columns A to D and the first row frozen set by the same
# SheetEdit (the calls that are accepted together with the replacement); the
# dimension is A1:N5000. Runs in the toolchain image like fixtures:blank, and
# is not a gate and not a member of verify: it prints the release build's
# output and the path of each workbook written, and checks nothing. A
# workbook already there is replaced.

.PHONY: fixtures\:rows

fixtures\:rows: ## Write rows-added.xlsx (a sheet of 5,000 rows written by NewWorksheet, and an empty sheet) and rows-replaced.xlsx (chart.xlsx with the rows of its sheet replaced by the same rows) into fixtures/generated/rows/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- rows fixtures fixtures/generated/rows'

# fixtures:row-height — writes eleven workbooks into fixtures/generated/row-height/,
# which git ignores, for `make excel:check F='fixtures/generated/row-height/*'
# ROWS='Sheet1!1,2,3,100'` to open on a Mac and print the row heights Excel
# shows. Each has the same first sheet `Sheet1` (row 1 with no height, row 2
# with the height H and customHeight) and is made from the engine's built-in
# blank workbook with its worksheet part replaced in every workbook, its
# styles part also replaced in 06, 07 and 10, and a theme part added (not
# replaced) in 10 (engine/fixtures-gen, row-height; no engine writer
# changes): 01-auto (Yu Gothic 11, no sheetFormatPr, H 20), 02-default-15
# (defaultRowHeight 15, H 15), 03-custom-20 (defaultRowHeight 20
# customHeight, H 20), 04-custom-30 (30, H 30), 05-dy-descent (03 and x14ac:dyDescent), 06-known-fonts (05 and
# x14ac:knownFonts in the styles), 07-calibri-cell-font (Calibri 11 Normal, A1
# in Yu Gothic 11), 08-ms-gothic, 09-arial-10, and 10-theme (font scheme minor
# and a theme whose fonts are Yu Gothic), and 11-sheet-views (03 and a
# sheetViews with one sheetView in the worksheet, which 01 to 10 do not have).
# Runs in the toolchain image like
# fixtures:rows, and is not a gate and not a member of verify: it prints the
# release build's output and the path of each workbook written, and checks
# nothing. A workbook already there is replaced.

.PHONY: fixtures\:row-height

fixtures\:row-height: ## Write eleven workbooks of two rows under different fonts and row heights into fixtures/generated/row-height/ (gitignored), for make excel:check ROWS=
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- row-height fixtures/generated/row-height'

# fixtures:cells-edit — writes each workbook of fixtures/ again with cells of
# its first sheet written, the hidden values of merged ranges cleared and rows
# appended by the engine (engine/write's SheetEdit) into
# fixtures/generated/cells-edit/, which git ignores, for `make excel:check` to
# open on a Mac and show that Excel accepts what the edits write. On the first
# sheet, when it is a worksheet: the first five cells that hold a value and no
# formula (and are not in the range of an array formula, a data table or a
# table) get a number, a string, a date, a boolean and an error value, and the
# sixth (A1 when there is none and A1 is not in a table) the cell format 0;
# AA2000 to AE2000, which no workbook has, get a number, a string, a boolean,
# an error value and a date; row 500 is 24 points high with a number in AA500;
# AA1000:AB1001 is merged (AD3000:AE3001 when the sheet has a merged range or a
# table over a cell of AA1000:AB1001), a string is written in its cell AB1000
# and the values of the range are cleared, as are those of each merged range of
# the sheet that holds no formula, shares no cell with a table and holds none
# of the cells written; and three rows (a number, a string, a date) are
# appended two rows after the last row. No value is written over a cell that
# holds a formula (A1 gets the cell format 0 even when it holds one), and no
# recalculation is asked for (the cached values of the formulas that refer to a
# cell written stay as they were). No cell in the range of a table is written
# over or cleared (Excel repairs a table whose header cell does not hold the
# string that is the `name` of its `tableColumn`); when the tables of the sheet
# are not known (a table part cannot be read, or the sheet's relationships are
# not all known), no value and no cell format 0 is written over a cell the
# sheet has and no merged range the sheet already had is cleared (the merge the
# command makes is still cleared). The name and the extension are the
# workbook's own. Standard output has the path of each workbook written and an
# indented line for each edit that was not made as said (fewer than five cells
# to write over, no cell format 0 because A1 is in a table, the tables not
# known, a merge made at the second range or at none); a workbook the engine
# refuses or cannot read is skipped, with `skipped`, its path and why on a
# line, and the others are written. From pivot.xlsx it also writes
# pivot-refresh.xlsx: the numbers 200, 300, 500 and 100 in B2 to B5 of the
# sheet Data (the body of its table, when that has no totals row; the header
# row is never written over) and a number in AA2000, and the pivot cache
# definition that reads the table set to refresh when Excel opens the workbook
# (refreshOnLoad, engine/write's PivotRefresh), so the pivot table's total
# changes when Excel opens it. Runs in the toolchain image like
# fixtures:layout, and is not a gate and not a member of verify: it prints the
# release build's output, and proves nothing. A workbook already there under
# the same name is replaced.

.PHONY: fixtures\:cells-edit

fixtures\:cells-edit: ## Write each workbook of fixtures/ with cells written in its first sheet, the hidden values of merged ranges cleared and rows appended, and pivot-refresh.xlsx from pivot.xlsx, into fixtures/generated/cells-edit/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- cells-edit fixtures fixtures/generated/cells-edit'

# fixtures:formulas — writes each workbook of fixtures/ twice with twelve
# formulas in its first worksheet (engine/write's `formula::prepare`,
# `SheetEdit::set_cell` and `metadata::dynamic_array`) into
# fixtures/generated/formulas/, which git ignores, for `make excel:check` to
# open on a Mac and show that Excel accepts what the writer makes and which
# values it calculates. AA2000 to AA2011 get, each as a formula with a cached
# value but AA2002: SEQUENCE(1,3) and SORT as dynamic array formulas, XLOOKUP,
# XMATCH, LET, LAMBDA (also with an optional parameter, as a dynamic array
# formula), REGEXTEST, CONCAT, XLOOKUP that returns #N/A, an array formula
# (AA2000:AC2000*2) and SUM. The workbook asks Excel to calculate on open
# (StructureEdit::recalculate_on_load, which also removes the calcChain).
# `<stem>-formulas.<ext>` is that workbook, and `<stem>-other-apps.<ext>` is
# it with every worksheet written again by `CachedValues` (no formula cell
# keeps its `<v>`, the formulas of the workbook too) and `xlsx-graft` as the
# Application of docProps/app.xml. The same two are made from the built-in
# blank workbook with one worksheet `Sheet1`: `formulas-new.xlsx` and
# `formulas-new-other-apps.xlsx`. Standard output has the path of each
# workbook written; a workbook the engine refuses or cannot read, or whose
# first sheet is not a worksheet, is skipped, with `skipped`, its path and why
# on a line, and the others are written. For a skipped workbook, the command
# removes both of its workbooks from the folder: the one written before the
# refusal and the ones a previous run left. Runs in the toolchain image like
# fixtures:layout, and is not a gate and not a member of verify: it prints the
# release build's output, and proves nothing. A workbook already there under
# the same name is replaced.

.PHONY: fixtures\:formulas

fixtures\:formulas: ## Write each workbook of fixtures/ with twelve formulas in its first worksheet and a copy for other applications (no cached values, Application xlsx-graft), and the same two from the blank workbook, into fixtures/generated/formulas/ (gitignored), for make excel:check
	$(CARGO_IN_DOCKER) 'cd /repo && cargo run --manifest-path engine/Cargo.toml -p xlsx-graft-fixtures-gen \
		--release --locked $(CARGO_JOBS) -- formulas fixtures fixtures/generated/formulas'
