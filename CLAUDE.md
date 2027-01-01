# xlsx-graft

> AI-only: token-dense repo map for coding agents; humans start at [README.md](README.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

A Rust engine that reads, verifies, creates and edits xlsx workbooks, served to
SDKs, a CLI and MCP from one engine.

Rust workspace lives in `engine/` (crates named `xlsx-graft-<dir>`).

## Rulebooks

| You need | Read |
| --- | --- |
| how to write and split Rust here: file length, module splits, test placement, coverage, errors, untrusted input, `unsafe` | [docs/guidelines.md](docs/guidelines.md) — read it before writing engine code |
| adding or changing a language SDK: supported versions, the `sdk:*:<lang>` gates, finding the engine library, calling the C ABI | [docs/sdk.md](docs/sdk.md) |
| making a release: what each registry needs, the order, recovering from a failed publish | [docs/release.md](docs/release.md) |
| the commands that check anything | the comment block at the top of the [Makefile](Makefile); `make help` |

## Rules that bite

- No local cargo: the host has no Rust toolchain on purpose. Every check runs
  through `make` (Docker). **A correctness claim names the make target that
  said so and its PASS line** — never a hand-built `docker run … cargo …`
  equivalent. A PASS line names the command that ran, variables included
  (not `V=` / `JOBS=` / `MUTANTS_JOBS=` / `CARGO_VOLUME=` / `JVM_GRADLE_SEED=`, which change
  how a gate runs, not what it checks): one carrying `LATEST=1`, `RUBY_VER=`, `PYTHON_VER=`,
  `DOTNET_VER=`, `JVM_VER=`, `JS_VER=`, `PHP_VER=`, `GO_VER=`, `RELEASE_PLATFORMS=`,
  `P=` or `F=` is a narrowed run, and the bar is the bare name. If the command you need is
  missing, add a target rather than typing a one-off.
- Each gate target (`verify`, `engine:verify` / `lint` / `budget` /
  `fmt` / `clippy` / `test` / `coverage` / `capi-abi` / `capi-lib` / `napi` /
  `cli-bin` / `mcp-bin` / `deny` / `licenses` / `advisories` / `mutants`, `release:dry-run` / `release:dry-run:<registry>` and `version:check`, `bench:memory`, and `sdk:verify` / `test` /
  `lint`, each also `:ruby`, `:python`, `:dotnet`, `:jvm`, `:js`, `:php` and `:go`) prints ONE PASS/FAIL line, exits
  0 on PASS and non-zero on FAIL (the gate's own code is in the FAIL line and
  the `# exit` header of `last-error.log`), and keeps the full log in
  `.make-logs/`. A gate failure (without `V=1`) always lands at
  `.make-logs/last-error.log`. `V=1` streams the raw output instead (no log).
  The fix-applying targets (`engine:format` / `lock` / `update` /
  `licenses-write`,
  `sdk:lock:ruby` / `sdk:lock:python` / `sdk:lock:dotnet` / `sdk:lock:jvm` /
  `sdk:lock:js` / `sdk:lock:php` / `sdk:lock:go`, `bench:lock`, `sdk:format:jvm` /
  `sdk:format:js` / `sdk:format:php` / `sdk:format:go`) print their raw output.
- `make bench:compare` and `make bench:cli` are not gates and not members of
  `make verify` (the result changes with the machine and the day): they read
  the four workbooks `make fixtures:generate` writes with the Ruby xlsx gems
  (`bench:compare` only) and the CLI, write the rows of the two shared
  workbooks with rubyXL, caxlsx, fast_excel, openpyxl and the CLI's `write`, and edit
  the two shared workbooks with rubyXL, openpyxl and the CLI's `write` (bench/ruby/plan/writes.rb:
  the CLI's write and edit read the NDJSON that fixtures-gen's `shared-ops` writes into
  `fixtures/generated/shared-ops/`) (bench/ruby, in Docker, 8 GiB), and write
  the peak memory and time to `dist/bench/compare.{json,md}` /
  `dist/bench/cli.{json,md}` (three tables of the runs ("Reading and verifying",
  "Writing" and "Editing") and one of the loading alone; `bench:cli` has only the CLI's readers).
  `BENCH_READERS=<reader>,<reader>` (names in bench/ruby/plan.rb) narrows
  either to those readers; `bench:memory` measures the CLI's readers
  (`--only cli`, mk/bench/memory.mk).
- `make bench:try` is not a gate and not a member of `make verify` either: it
  runs every writer (rubyXL, caxlsx, fast_excel with bench/ruby/write.rb,
  openpyxl with bench/python/write.py, and the CLI's `write` with the NDJSON
  that fixtures-gen's `shared-ops` writes) and every editor (rubyXL, openpyxl
  and the CLI) once on a workbook of `BENCH_TRY_ROWS` rows (10), in the bench
  image (Docker), with the command, input and check that bench/ruby/plan.rb
  gives compare.rb, and compares every value of every row of each workbook
  written, read back with the CLI's `read --format json`, with the expected
  one. It prints a line `PASS <reader>` or
  `FAIL <reader>: <why>` for each run (the reader's name in plan.rb, such as
  `rubyxl_write`), for the loading alone of each of the six library readers
  (its script with `--require-only`) a line `PASS startup <reader>` or
  `FAIL startup <reader>: <why>`, and one line `PASS openpyxl has lxml` or
  `FAIL openpyxl has lxml: <why>` (openpyxl is meant to run with lxml), not one
  PASS/FAIL line, and exits non-zero when one fails.
- `make fixtures:repack` is not a gate and not a member of `make verify`: it
  writes each workbook of `fixtures/` again with the engine's writer
  (engine/fixtures-gen, in Docker) into `fixtures/generated/repacked/`, as it
  is and with `docProps/app.xml`'s Application rewritten, for
  `make excel:check F='fixtures/generated/repacked/*'` to open on a Mac.
- `make fixtures:cells` is not a gate and not a member of `make verify`: it
  writes `cells-1900.xlsx`, `cells-1900-strict.xlsx` and `cells-1904.xlsx`,
  workbooks of cell values written with the engine's cell writer
  (engine/fixtures-gen, in Docker), into `fixtures/generated/cells/`, for
  `make excel:check F='fixtures/generated/cells/*.xlsx'` to open on a Mac.
- `make fixtures:styles` is not a gate and not a member of `make verify`
  either: it writes each workbook of `fixtures/` again with a cell format
  from engine/style's `StylesEdit` on each of A1 to A18 of its first
  worksheet (engine/fixtures-gen, in Docker) into
  `fixtures/generated/styles/`, for
  `make excel:check F='fixtures/generated/styles/*'` to open on a Mac.
- `make fixtures:structure` is not a gate and not a member of `make verify`
  either: it writes each workbook of `fixtures/` twice with engine/write's
  `StructureEdit` (engine/fixtures-gen, in Docker) into
  `fixtures/generated/structure/`: `<stem>-rename` (the first sheet renamed,
  a sheet added first, the last sheet moved, a defined name set) and
  `<stem>-delete` (a sheet added last, the first sheet deleted), for
  `make excel:check F='fixtures/generated/structure/*'` to open on a Mac.
- `make fixtures:layout` is not a gate and not a member of `make verify`
  either: it writes each workbook of `fixtures/` with engine/write's
  `SheetEdit` on its first worksheet (`AA1000:AB1001` merged, columns B to D
  and F sized, rows 1 and 500 sized, the first row and column frozen, a
  protection with a password) and `StructureEdit` on its sheets (the last
  active, the second hidden, the third very hidden) (engine/fixtures-gen, in
  Docker) into `fixtures/generated/layout/`, for
  `make excel:check F='fixtures/generated/layout/*'` to open on a Mac.
- `make fixtures:blank` is not a gate and not a member of `make verify`
  either: it writes the built-in blank workbook of engine/write's `blank` as
  it is (`blank.xlsx`) and workbooks made from it by the create procedure
  (`blank-created.xlsx`: a first sheet `Sheet1` with values, a second sheet
  `Data`; `blank-font.xlsx`: the same with the font Yu Gothic 11 and no
  `sheetFormatPr`, so Excel computes the row height from the font;
  `blank-row-height.xlsx`: Yu Gothic 11 and the row height 20;
  `blank-styled.xlsx`: the built-in styles part replaced by one of
  `StylesEdit::blank` with a cell format, added as `xl/styles2.xml`, and a
  `docProps/core.xml` with created and modified dates; `blank-modified.xlsx`:
  that workbook with its modified date written anew) (engine/fixtures-gen, in
  Docker) into `fixtures/generated/blank/`, for
  `make excel:check F='fixtures/generated/blank/*'` to open on a Mac.
- `make fixtures:ops` is not a gate and not a member of `make verify`
  either: it writes the workbooks of write sessions of engine/host's
  `write_path` (engine/fixtures-gen, in Docker) into `fixtures/generated/ops/`,
  for `make excel:check F='fixtures/generated/ops/*'` to open on a Mac. The
  ops are NDJSON in `engine/fixtures-gen/src/ops/`: `ops-create.xlsx` (`create`,
  `addSheet` `Sheet1` and `save` with created and modified dates, a workbook
  of one empty sheet with a `docProps/core.xml`), `ops-create-font.xlsx`
  (the same with the font Yu Gothic 11 and the row height 20),
  `ops-formulas.xlsx` (`create`, `addSheet` of `Formulas`, a `rows` op of
  formulas with results, a `cell` op of an array formula and one of a formula
  that spills, and `save` with created and modified dates; the workbook asks
  Excel to calculate it when it is opened and holds a metadata part),
  `ops-sheets.xlsx` (`create`, `addSheet` of three sheets, `renameSheet`,
  `moveSheet`, `setSheetState`, `activateSheet`, `setDefinedName`,
  `removeDefinedName`, a `style` declaration and `save` with created and
  modified dates), `ops-rows.xlsx` (`create`, `addSheet` of `Rows` and
  `Empty`, three `style` declarations and, in `Rows`, a `rows` op with typed
  columns and cell formats, a row without its `row`, a row 30 points high, a
  string of 32,768 characters, which is cut by one, three `cell` ops, a
  `merge`, two `columnWidth` ops, a `freezePanes`, a `protectSheet` with a
  password and a fixed salt, and `save` with created and modified dates),
  `ops-auto-filter.xlsx` (`create`, `addSheet` of `Sales 2026` and `Plain`, a
  `rows` op and an `autoFilter` in each, a `freezePanes` in the first, a
  `renameSheet` of `Plain` after its filter, and `save` with created and
  modified dates; the defined names of the ranges of the filters are hidden),
  `ops-add-table.xlsx` (`create`, `addSheet` of `Report`, an `addTable` of a
  table `Sales` whose rows a `rows` op writes after it, a `renameSheet` to
  `Sales 2026`, `addSheet` of `Side by side` with two `addTable` ops next to
  each other, one with a dark style, no filter buttons and a header that needs
  `_xHHHH_` escapes, one with a `lastRow` and no style, an `autoFilter` beside
  them, a `cell` op of a formula that names the table `Sales`, and `save` with
  created and modified dates), `ops-links.xlsx` (`create`, `addSheet` of `Links`
  and `My Data`, a `setDefinedName`, a `style` of a blue underlined font, a `rows`
  op in each sheet, in `Links` seven `hyperlink` ops: to a URL with a `tooltip`,
  one with a `#`, one with `[ ]` and Japanese, a mail address, a cell and a range
  of `My Data` and the defined name, a `renameSheet` of `My Data` after them, and
  `save` with created and modified dates), `ops-notes.xlsx` (`create`, `addSheet`
  of `Notes` and `Narrow`, in `Notes` a `rows` op and six `note` ops: one of two
  lines, two of `A1`, whose second takes the place of the first, one with no
  author, one in the last column and one in the last row; in `Narrow` a
  `columnWidth` of 26 narrow columns, a `note` and a `hyperlink` on `B2`, a
  `renameSheet` of it, and `save` with created and modified dates), and
  for each workbook of `fixtures/` `<stem>-opened.<ext>` (`open` and `save`
  with a new modified date), `<stem>-sheets.<ext>` (`open`, `addSheet` at
  position 1, `setDefinedName`, `activateSheet` and `save` with a new
  modified date) and `<stem>-rows.<ext>` (`open`, `addSheet` at position 1,
  two `style` declarations, a `rows` op that uses them and `save` with a new
  modified date) and `<stem>-layout.<ext>` (`open`, then on its first
  worksheet a `merge` of `AA1000:AB1001`, a `merge` of `AD1000:AE1001` that
  an `unmerge` removes, two `columnWidth` ops (the second `null`), three
  `rowHeight` ops (the last `null`), a `freezePanes`, a `protectSheet` with a
  password and a fixed salt, and `save` with a new modified date) and
  `<stem>-formulas.<ext>` (`open` with Excel 2024 in `targets` and LibreOffice
  24.8 in `bestEffort`, `addSheet` at position 1, a `rows` op of formulas with
  results, a `cell` op of a formula that spills and one of an array formula,
  and `save` with a new modified date; the workbook is asked to calculate on
  load, the cached values of the formulas it had and the results are removed,
  and its `Application` is `xlsx-graft`) and `<stem>-cells.<ext>` (`open`, two
  `style` declarations, then on its first worksheet a `cell` op of a style
  alone on each of `A1:C3`, and in `AA2000` to `AF2000` `cell` ops of a
  value, a value with a style, two styles on one cell, a replaced format,
  `null` and a formula, and `save` with a new modified date) and `<stem>-append.<ext>` (`open`, then on
  its first worksheet a `cell` op in `AA1000` and one in `AB1001`, a `merge` of
  `AA1000:AB1001` that clears values, two `appendRows` ops whose rows leave
  out `row`, and `save` with a new modified date) and `<stem>-table.<ext>`
  (`open`, then on its first worksheet an `addTable` of a table `Added_Table`
  at `AA1000` without a `lastRow`, `cell` ops in `AA1001` and `AB1001`, the row
  below its header, and `save` with a new modified date) and `<stem>-links.<ext>`
  (`open`, then on its first worksheet a `hyperlink` op on `AA1000:AB1000` to a URL
  and one on `AA1001` to its `A1`, a `cell` op of a text in each, and `save` with a
  new modified date) and `<stem>-notes.<ext>` (`open`, then on its first worksheet
  a `note` op on `A1` and one on `AA1000`, a `cell` op of a text in `AA1000`, and
  `save` with a new modified date) and `chart-replace.xlsx`
  (`chart.xlsx`: `open`, a `replaceRows` op on its first worksheet and `save`
  with a new modified date) and `pivot-ops.xlsx` (`pivot.xlsx`: `open`, a
  `style` declaration, a `cell` op of a number in each of `B2` to `B5` of its
  sheet `Data`, the body of its table, a `cell` op of a style alone on `B1`, a
  header cell of the table, and `save` with a new modified date; the pivot
  cache definition that reads the table is set to refresh when the workbook is
  opened) and `pivot-follow.xlsx` (`pivot.xlsx`: `open`, an `appendRows` op of
  two rows right under the table of its sheet `Data`, and `save` with a new
  modified date; the table covers the rows) and `pivot-reorder.xlsx`
  (`pivot.xlsx`: `open`, a `replaceRows` op of the sheet `Data` with the names of
  the columns of its table in another order and two rows, and `save` with a new
  modified date; the table shrinks and its columns keep their ids).
- `make fixtures:rows` is not a gate and not a member of `make verify`
  either: it writes `rows-added.xlsx` and `rows-replaced.xlsx`
  (engine/fixtures-gen, in Docker) into `fixtures/generated/rows/`, for
  `make excel:check F='fixtures/generated/rows/*'` to open on a Mac.
  `rows-added.xlsx` is made from the built-in blank workbook by the create
  procedure. Its first sheet `Rows` is an engine/write `NewWorksheet` of
  5,000 rows streamed with a `RowsWriter` (strings that need `_xHHHH_`
  escapes or are cut, numbers, booleans, error values, dates, times,
  date-times, elapsed times and a format-only cell, every 500th row 30 points
  high, with column widths, a frozen row, merged cells and a protection). Its
  second sheet `Empty` has no rows. `rows-replaced.xlsx` is
  `fixtures/chart.xlsx` with the rows of its first sheet replaced by
  `SheetEdit::replace_rows` with the same 5,000 rows and a last row 5,002
  that has a height and no cell, with column widths and a frozen row set by
  the same `SheetEdit`.
- `make fixtures:row-height` is not a gate and not a member of `make verify`
  either: it writes eleven workbooks (engine/fixtures-gen, in Docker) into
  `fixtures/generated/row-height/`, for
  `make excel:check F='fixtures/generated/row-height/*' ROWS='Sheet1!1,2,3,100'`
  to open on a Mac and print the row heights Excel shows. Each has the same
  two rows of `Sheet1` (row 2 with a height) under a different combination of
  the Normal style's font, `sheetFormatPr` and `x14ac:dyDescent`, and is made
  from the built-in blank workbook with its worksheet part replaced in every
  workbook, its styles part also replaced in three (6, 7 and 10), and a theme
  part added (not replaced) in one (10). Only the last (11) has a
  `sheetViews`, which the engine's writers always write, in its worksheet
  part.
- `make excel:save-formulas FORMULAS=<file>` is not a gate and not a member
  of `make verify` either: on a Mac, Excel for Mac sets the formulas of the
  file (a line `<cell> <formula>` each, such as `A1 =SEQUENCE(1,3)`) in a new
  workbook and saves it as .xlsx, and the target then prints the `<f>` of each
  cell of the saved `xl/worksheets/sheet1.xml` as JSON (scripts/excel-formulas, on the
  host), to fill the prefixes of the compat table with the form Excel saves.
- `make fixtures:cells-edit` is not a gate and not a member of `make verify`
  either: it writes each workbook of `fixtures/` with engine/write's
  `SheetEdit` on its first worksheet (the first five cells that hold a value
  and no formula written over, `AA2000` to `AE2000` and `AA500` written, row
  500 sized, `AA1000:AB1001` merged and its hidden values cleared, the
  merged ranges of the sheet that hold no formula cleared, three rows
  appended at the end; no value is written over a formula's cell, no cell in
  the range of a table is written over or cleared, and no recalculation is
  asked for), and from `pivot.xlsx` also `pivot-refresh.xlsx` (the numbers of
  `B2` to `B5` of its sheet `Data`, the body of its table, and `AA2000`
  written, and the pivot cache definition that reads the table set to refresh
  on load by engine/write's `PivotRefresh`) (engine/fixtures-gen, in Docker)
  into `fixtures/generated/cells-edit/`, for
  `make excel:check F='fixtures/generated/cells-edit/*'` to open on a Mac.
- `make fixtures:formulas` is not a gate and not a member of `make verify`
  either: it writes each workbook of `fixtures/` twice with twelve formulas in
  `AA2000` to `AA2011` of its first worksheet (engine/write's
  `formula::prepare`, `SheetEdit` and the dynamic array metadata, with
  `StructureEdit::recalculate_on_load`): `<stem>-formulas.<ext>` and
  `<stem>-other-apps.<ext>` (that workbook with `CachedValues` on every
  worksheet and `set_application`), and the same two from the built-in blank
  workbook (`formulas-new.xlsx`, `formulas-new-other-apps.xlsx`)
  (engine/fixtures-gen, in Docker) into `fixtures/generated/formulas/`, for
  `make excel:check F='fixtures/generated/formulas/*' CELLS='Sheet1!AA2000:AC2011'`
  to open on a Mac (`pivot.xlsx` and `table.xlsx` have their first sheet
  `Pivot` and `Data`, so name that sheet in `CELLS`).
- `make bench:memory` is the one bench target that is a gate and a member of
  `make verify`: it runs the CLI's `read`, `verify` and `write` on
  `shared-100000.xlsx` and `shared-1000000.xlsx`; `write` runs twice, writing a
  new workbook (`cli_write`) and editing the shared workbook (`cli_edit`), and
  reads the NDJSON that fixtures-gen's `shared-ops` writes
  (bench/ruby/compare.rb, then bench/ruby/memory.rb), and fails when the peak
  RSS on 1,000,000 rows passes `BENCH_MEMORY_PEAK_MIB` (64;
  `BENCH_MEMORY_WRITE_PEAK_MIB`, 32, for `cli_write`;
  `BENCH_MEMORY_EDIT_PEAK_MIB`, 32, for `cli_edit`) or the one on 100,000
  rows plus `BENCH_MEMORY_GROWTH_MIB` (32). It also runs a write session of
  the worst ops: fixtures-gen's `ops-worst` writes the NDJSON (`create`, 8
  sheets and, on each, `rows` lines of nearly 1 MiB of rows with no cell, of
  rows of 16,384 tagged cells, of rows of 16,384 cells that are the string
  `"a"` written as an escape, and of cells of strings of 32,767 characters
  written as `\uXXXX` escapes, the declaration of 16,384 columns, a `style`
  and a `setDefinedName` of nearly 1 MiB, `save`; it also writes
  `ops-worst-policy.json`, the default policy but for `maxFormulaBytes`, raised
  to 1 MiB) and the CLI's `write --policy` runs it from its standard input with
  the default limits, verifying the workbook it writes; its peak RSS must stay
  under `BENCH_MEMORY_OPS_PEAK_MIB` (32). `ops-worst` also writes
  `links-worst.ndjson`, a session of 65,530 `hyperlink` ops whose links take
  nearly the 15 MiB they may, which the CLI's `write` runs the same way
  (`cli_links`); its peak RSS must stay under `BENCH_MEMORY_LINKS_PEAK_MIB`
  (80), and `notes-worst.ndjson`, a session of 65,536 `note` ops that take the
  15 MiB (`cli_notes`, `BENCH_MEMORY_NOTES_PEAK_MIB`, 64). It checks no
  time. The limits and how they
  were chosen are in [docs/benchmarks.md](docs/benchmarks.md); change them
  only with that page's table measured again.
- **Never wrap a gate** in a pipe (`| tail`), in `; echo $?`, or in `make -n`.
  The first two report the wrong exit code; the Makefile refuses the third.
- GNU Make 4 or newer. The Makefile refuses 3.81 (macOS's) and names the fix.
- Every gate is `--locked`: after a `Cargo.toml` edit run `make engine:lock`
  and commit `engine/Cargo.lock`, then run `make engine:licenses-write` and
  commit `THIRD-PARTY-LICENSES` (`engine:licenses` is a member of
  `engine:verify`).
- `make verify` is the whole bar: every scope's `<scope>:verify` (today
  `engine:verify` and `sdk:verify`), `release:dry-run`, `bench:memory`, **every SDK on every
  supported line**,
  the floor included. `LATEST=1` narrows each SDK to its latest stable line
  for a faster local run; it is not the bar. CI runs the same members as
  parallel jobs with `V=1`, listed by `make ci:matrix` (one for the engine,
  one for `release:dry-run`, one for `bench:memory`, one per SDK line), and its required `make verify` job passes only when all
  of them do (`.github/workflows/ci.yml`); a check CI needs is a make target,
  never a workflow step. `engine:advisories` and `engine:mutants` are gates
  but not members of `verify`: what they check is not fixed by the commit
  alone (advisories changes with the day, mutants with `BASE` and the working
  tree).
- `make engine:verify` is the engine's bar: line budget + `//!` headers + every
  crate's `[lints] workspace = true` + the toolchain pins (the Makefile's
  versions equal `docker/toolchain.Dockerfile`'s, and the pinned image holds
  the versions `TOOLCHAIN_HOLDS` names) + `fixtures/` (every workbook there
  has its row in `fixtures/README.md` and each row its workbook, the folder holds
  only the workbooks, the README and AppleScripts (an untracked Finder
  `.DS_Store` and the gitignored `generated/` aside; a file git tracks in
  `generated/` fails, and without git or outside a git work tree
  `generated/` existing fails) and no symbolic link, each workbook holds
  only the kinds of part the check lists, the account fields (`creator`,
  `lastModifiedBy`, `Company`, `Manager`) and `HyperlinkBase` are empty
  or absent, `absPath`, `alternateUrls`, `refreshedBy`, `fileSharing`,
  `securityDescriptor` and home folder paths are absent, each external
  target is a file name alone, an Office Script list is the reviewed
  placeholder, and a VBA project is only `macro.xlsm`'s, by the SHA-256 of
  the reviewed one, which holds the one home folder path allowed), cargo
  deny over the licenses, duplicate versions and sources of the dependencies
  (`engine/deny.toml`, `engine:deny`), `THIRD-PARTY-LICENSES` equal to what
  cargo-about writes from `engine/Cargo.lock`, with every NOTICE file of the
  dependencies in it (`engine:licenses`), fmt,
  clippy `-D warnings` (with the workspace lints in `engine/Cargo.toml`),
  tests at **100% line coverage over the whole workspace**, doctests, and
  the C ABI check (the built shared library's `xlsx_graft_*` exports match
  `engine/capi/include/xlsx_graft.h`).
- `make sdk:verify:ruby` is the Ruby SDK's bar on every line in `RUBY_LINES`
  (`mk/sdk/ruby.mk`, the floor first and the latest last; `LATEST=1` or
  `RUBY_VER=<line>` narrows it): rubocop + rspec at **100% line
  coverage** + the gem built, installed into its own `GEM_HOME` and loaded
  against `dist/capi/local/`, built first by `engine:capi-lib`.
- `make sdk:verify:python` is the Python SDK's bar on every line in
  `PYTHON_LINES` (`mk/sdk/python.mk`, the floor first, the latest last and
  every line between them; `LATEST=1` or `PYTHON_VER=<line>` narrows it):
  ruff (format + check) + mypy `--strict` + pytest at **100% line
  coverage** + the wheel built, installed into its own venv and loaded
  against `dist/capi/local/`, built first by `engine:capi-lib`.
- `make sdk:verify:dotnet` is the .NET SDK's bar on every line in
  `DOTNET_LINES` (`mk/sdk/dotnet.mk`, the floor first and the latest last,
  each pinned to an SDK release; `LATEST=1` or `DOTNET_VER=<line>` narrows
  it): `dotnet format` + the analyzers as errors + xUnit at **100% line
  coverage** + the nupkg packed, restored into a project and package cache of
  its own and loaded against `dist/capi/local/`, built first by
  `engine:capi-lib`.
- `make sdk:verify:jvm` is the Java SDK's bar on every line in `JVM_LINES`
  (`mk/sdk/jvm.mk`, the floor Java 8 first and the latest last, LTS lines
  only, each pinned to a Temurin release; `LATEST=1` or `JVM_VER=<line>`
  narrows it): Spotless + javac lint as errors + javadoc doclint on the
  tools' JDK, then on the line's own JVM JUnit at **100% line coverage** +
  the jar published to a Maven repository of its own, resolved by a build of
  its own and loaded against `dist/capi/local/`, built first by
  `engine:capi-lib`.
- `make sdk:verify:js` is the JS SDK's bar on every line in `JS_LINES`
  (`mk/sdk/js.mk`, the floor first and the latest last, each pinned to a
  Node.js release; `LATEST=1` or `JS_VER=<line>` narrows it): Biome (lint +
  format) + tsc + Vitest at **100% line coverage** + the npm package packed,
  installed into a project of its own and loaded with `import` and `require()`
  against `dist/napi/local/xlsx_graft.node`, the Node.js addon built first by
  `engine:napi` (not the C ABI library).
- `make sdk:verify:php` is the PHP SDK's bar on every line in `PHP_LINES`
  (`mk/sdk/php.mk`, the floor first and the latest last, each pinned to a PHP
  release; `LATEST=1` or `PHP_VER=<line>` narrows it): php-cs-fixer +
  PHPStan (level max) + `composer validate --strict` + PHPUnit at **100% line
  coverage** + the package archived by `composer archive`, installed into a
  project of its own and loaded against `dist/cli/local/xlsx-graft`, the CLI
  built first by `engine:cli-bin` and run as a subprocess (not the C ABI
  library).
- `make sdk:verify:go` is the Go SDK's bar on every line in `GO_LINES`
  (`mk/sdk/go.mk`, the floor first and the latest last, each pinned to a Go
  release; `LATEST=1` or `GO_VER=<line>` narrows it): gofmt + `go vet` (also
  for Windows) + golangci-lint + `go test -race` at **100% statement
  coverage** + the module copied out as the proxy would zip it, required
  through a `replace` by a module of its own, built and run against
  `dist/cli/local/xlsx-graft`, the CLI built first by `engine:cli-bin` and
  run as a subprocess (not the C ABI library).
- `make release:dry-run` checks, on every pull request, that what a release
  publishes passes its registry's own package checks and holds the license
  files, and publishes nothing (no token; the network is read for
  dependencies only): `version:check` (the crates' path dependencies and the
  SDK manifests carry the workspace's version) and
  a dry run for each registry, a target of its own: `release:dry-run:crates`
  (`cargo publish --dry-run` of the CLI, MCP and engine crates; capi and napi
  say `publish = false`, they ship in the SDK packages), `:rubygems`, `:pypi`
  (`twine check`), `:nuget`, `:maven` (the bundle, signed with a key generated for
  the run), `:npm` (`npm publish --dry-run`), `:packagist`, `:go` and `:workflow` (the
  publish workflow starts only by hand, in the `release` environment, with the
  credentials each job needs and no more). Each registry's dry run checks the
  license files in what it publishes. Details:
  [docs/sdk.md](docs/sdk.md) § Platform packages.
- `make release:native` and `make release:assemble` build the platform packages
  of a release (gems, wheels, CLI archives; the other languages follow) from
  the engine of each platform in `scripts/release/platforms.tsv`. They are
  **not** members of `make verify` (five platforms build on five runners) and
  publish nothing; `.github/workflows/release-artifacts.yml`, started by hand,
  runs them. Locally they cover the Linux platform of the Docker host;
  `RELEASE_PLATFORMS=<slug>` narrows `release:assemble` to it. Details:
  [docs/sdk.md](docs/sdk.md) § Platform packages.
- **Rust here grows long files, so length is gated**: ≤300 lines per non-test
  file (aim for ≤160 in a new one; not gated), 150 per function. Before
  editing, `wc -l` the files you will touch and plan the split (`foo.rs` +
  `foo/<concern>.rs`, no `mod.rs`); never trim comments or tests to fit.
  Details: [docs/guidelines.md](docs/guidelines.md) § File length.
- A new spec citation names, by its year, the edition
  [README.md § Specifications](README.md#specifications) gives
  (`ECMA-376-1:2016 §…`), and none where it gives none; an older edition
  only to compare with it, also by its year (`ECMA-376-2:2012 §…`). That
  section's "Which rule wins": in reading and verifying, MS-OI29500 overrides
  ECMA-376 and Excel as seen overrides MS-OI29500 (name which Excel and the
  note it overrides); what the writer makes (not what it carries over from
  a template) breaks neither ECMA-376 nor MS-OI29500, and never takes a
  form admitted only because Excel opens it.
- No `unwrap` / `expect` / `panic!` outside tests, no `todo!` anywhere: every
  workbook is untrusted input and degrades to a diagnostic or an `Err`. A
  silenced lint carries `reason = "..."`.
- Plans and roadmap are not in this repository.
