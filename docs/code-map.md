# Code map

> **Audience: contributors** (human or AI) looking for the place to change.

Where things are, and what changes together. When this page and the code
disagree, the code is right: fix this page in the same pull request.

How to write the code is in [guidelines.md](guidelines.md), the SDKs' shared
contracts are in [sdk.md](sdk.md), releases are in [release.md](release.md),
and the commands that check anything are in the comment block at the top of
the [Makefile](../Makefile).

## Overview

```text
engine/                the Rust workspace; a crate is named xlsx-graft-<folder>
  core diagnostics xml spool cell formula package compat    foundations
  read verify style write                                   read, check, write
  reference                                                 the reference pages, embedded
  host                                                      what every host shares
  capi napi cli mcp                                         the hosts (napi is built on capi)
  fixtures-gen                                              development only: writes workbooks to try
sdk/<language>/
  ruby python dotnet jvm    load the C ABI shared library (capi)
  js                        loads the Node.js addon (napi)
  php go                    run the CLI as a subprocess
```

- Verifying, viewing and writing are in `engine/host`: every host calls it for
  what it offers (`napi` through `capi`; the MCP server has no tool that
  writes) and returns the same JSON. A change to what they do, or to the shape
  of a result, usually belongs there.
- `capi` and `cli` call `engine/read` directly to read rows. The CLI still
  writes the values it read with `engine/host/src/value.rs`.
- The dependencies of a crate are in its `Cargo.toml`. `write` does not
  depend on `read`.

## The engine's crates

Every file starts with a `//!` header that says what it is for
(`make engine:budget` checks that it is there), so
`head -1 engine/<crate>/src/*.rs` lists a crate's files with their purpose.

| Crate | What it does | Where to start |
| --- | --- | --- |
| `core` | the engine's version | `src/lib.rs` |
| `diagnostics` | the table of diagnostic codes and their JSON | `src/code.rs` (the table), `src/reason.rs` and `src/reason/` (the reasons), `src/table.rs` (the tables' macro), `src/op.rs` (the messages about an op) |
| `xml` | the only reader of untrusted XML | `src/stream.rs`, `src/reader.rs`, `src/rewriter.rs` (reads and writes at once), `src/guard.rs` (DTDs and the limits) |
| `spool` | scratch storage for what does not fit in memory | `src/spool.rs` (the trait), `src/spill.rs` |
| `package` | the zip container and OPC: parts, content types, relationships | `src/package.rs`, `src/zip.rs`, `src/part_name.rs`, `src/relationships.rs` |
| `cell` | the types of a cell's value, dates, `_xHHHH_` escapes, writing a `<c>` | `src/value.rs`, `src/encode.rs`, `src/escape.rs`, `src/serial.rs` |
| `formula` | the formula lexer; ask it what a formula holds | `src/lexer.rs`, `src/facts.rs` and `src/facts/`, `src/places.rs` (the elements that hold formulas), `src/splice.rs` |
| `compat` | functions and features by application version, and which are safe | `src/table/functions.rs`, `src/table/features.rs`, `src/targets.rs`, `src/safety.rs`, `src/prefix.rs` (`_xlfn.`) |
| `read` | streams a workbook's rows | `src/book.rs`, `src/sheet_rows.rs`, `src/shared_strings.rs`, `src/styles.rs`, `src/workbook_part.rs` |
| `verify` | finds dangerous content, damage and incompatibility | `src/lib.rs`, `src/parts.rs` (kinds of part), `src/formulas.rs` (functions), `src/structure.rs` and `src/sheet.rs` (what Excel repairs), `src/baseline.rs` (what a write added) |
| `style` | adds cell formats to a styles part | `src/edit.rs` (`StylesEdit`), `src/value.rs` (`Style`), `src/canonical.rs` (when two formats are one) |
| `write` | changes parts and keeps the rest as it is | [Who writes what](#who-writes-what) |
| `reference` | the pages the CLI and the MCP server serve, and the MCP skill | `pages/`, `src/embed.rs` (the table of pages), `skills/xlsx-graft/SKILL.md` |
| `host` | reads the policy and the rules, runs a verification, a view or a write, and builds the result's JSON | `src/policy.rs`, `src/rules.rs`, `src/report.rs`, `src/tree.rs`, `src/sheet.rs` (`describe_sheet`), `src/function.rs`, `src/value.rs` (the JSON and text of a value read), `src/rows.rs` (the JSON of rows to write), `src/save.rs` (saving and the check of what was saved), `src/write.rs` and `src/write/` |
| `capi` | the C ABI shared library | `src/abi/{book,rows,verify,view,write}.rs` (only the boundary), the files of the same names in `src/` (the decisions), `include/xlsx_graft.h` |
| `napi` | the Node.js addon | `src/call.rs` and `src/call/` (the work, covered by tests), `src/shim.rs` and `src/shim/` (the copy to JS values, outside the coverage) |
| `cli` | the commands | `src/{read,sheets,verify,tree,describe_sheet,describe_function,reference,write}.rs` |
| `mcp` | the MCP server | `src/tools.rs` (the table `TOOLS`) and `src/tools/`, `src/resources.rs`, `src/skills.rs`, `src/methods.rs`, `src/args.rs` |
| `fixtures-gen` | what `make fixtures:*` runs | `src/command.rs` (the table of subcommands) |

`capi`, `napi` and `fixtures-gen` are not published to crates.io; `capi` and
`napi` ship in the SDK packages.

### Who writes what

In `engine/write` and `engine/style`, each kind of change has one owner. Make a change through
its owner, never from a second place.

| What is changed | Owner | Where |
| --- | --- | --- |
| the package: parts added, replaced, removed | `PackageEdit` | `src/edit.rs` |
| sheets and defined names, recalculation, and what follows from them in other parts | `StructureEdit` | `src/structure/edit.rs` and `src/structure/edit/` |
| the content of a worksheet the workbook had | `SheetEdit` | `src/sheet/edit.rs` and `src/sheet/edit/` |
| a worksheet that was added | `NewWorksheet` | `src/sheet/new.rs` |
| rows | `RowsWriter` | `src/rows.rs` |
| a formula, made ready to store (prefixes) | `prepare` | `src/formula.rs` |
| the cached values of formulas, removed | `CachedValues` | `src/sheet/cached.rs` |
| the metadata part of dynamic arrays | `DynamicArray` | `src/metadata.rs` |
| a pivot cache's refresh on load | `PivotRefresh` | `src/pivot.rs` |
| the dates in `docProps/core.xml` | `set_core_dates` | `src/core_properties.rs` |
| a blank workbook | `blank::package` | `src/blank.rs` |
| cell formats in the styles part | `StylesEdit` | `engine/style/src/edit.rs` |

Several of them may change the same part, one after another: a worksheet is
changed by `StructureEdit`, `SheetEdit` and `CachedValues`. So the order
matters, and `PackageEdit` does not check it. The order, with its reasons, is
in `engine/host/src/write/save/edited.rs`.

### A write session

A session is NDJSON, one op a line, from `create` or `open` to `save`. The
header of `engine/host/src/write.rs` describes the whole; the files below are
in `engine/host/src/write/`.

| Step | Where |
| --- | --- |
| read the lines and apply them in order | `lines.rs`, `skeleton.rs` (the first pass over a line), `session.rs`, `apply.rs` |
| decode an op from JSON | `op.rs` (`create`, `open`, `save`), `sheet_op.rs` (sheets and defined names), `content_op.rs` (what a sheet holds), `style_op.rs`, `row_stream.rs` (rows) |
| apply it to an added sheet | `added.rs` and `added/` |
| apply it to a sheet the workbook had | `existing.rs` and `existing/` |
| the workbook's state, and saving it | `book.rs`, `styles.rs`, `styles_part.rs`, `arrays.rs` (dynamic arrays), `save.rs` and `save/` |
| why a session stopped, and the result's JSON | `stop.rs`, `report.rs` |

`cell`, `merge`, `columnWidth`, `freezePanes` and `protectSheet` work on both
kinds of sheet and take a different path on each: a change to one of them
usually needs both. The other ops on a sheet's content work on one kind only;
the header of `engine/host/src/write.rs` says which.

## The SDKs

The roles are the same in every language, and most files are named after them
in the language's own case. After a change in one language, look at the file
of the same role in the others.

| Language | Code | Tests | The boundary with the engine |
| --- | --- | --- | --- |
| Ruby | `sdk/ruby/lib/xlsx_graft/` | `sdk/ruby/spec/` | `capi.rb`, `library.rb` |
| Python | `sdk/python/src/xlsx_graft/` | `sdk/python/tests/` | `capi.py`, `library.py` |
| .NET | `sdk/dotnet/XlsxGraft/` | `sdk/dotnet/XlsxGraft.Tests/` | `Capi.cs`, `Library.cs` |
| Java | `sdk/jvm/src/main/java/io/github/kengos/xlsxgraft/` | `sdk/jvm/src/test/` | `Capi.java`, `Library.java` |
| JS | `sdk/js/src/` | `sdk/js/test/` | `addon.ts` |
| PHP | `sdk/php/src/` | `sdk/php/tests/` | `Cli.php`, `CliProcess.php` |
| Go | `sdk/go/` | `*_test.go` beside the code | `cli.go`, `process.go` |

The main roles, by their names in Ruby. The other languages join or name some
of them differently, and PHP and Go have no writing yet
([#214](https://github.com/kengos/xlsx-graft/issues/214),
[#215](https://github.com/kengos/xlsx-graft/issues/215)):

| Role | Files |
| --- | --- |
| reading rows | `xlsx_reader`, `book`, `sheet`, `row`, `cell_values` |
| verifying | `verifier`, `verify_call`, `verify_report` |
| viewing | `viewer`, `view_options`, `view_call`, `view_report`, `tree`, `grid` |
| writing | `writer`, `write_session` (a method for each op), `write_handle`, `session_lines`, `rows_op_lines` (splits rows into lines), `cell`, `cell_json`, `write_report`, `write_output` |
| shared | `result`, `diagnostic`, `report_errors`, `path_input` |

The supported versions of each language are in `mk/sdk/<language>.mk`.

## Everything else

| Where | What |
| --- | --- |
| `Makefile`, `mk/` | the gates and tools |
| `scripts/check-*.sh` | the checks behind `engine:budget` and other gates |
| `scripts/release/` | building and publishing the packages; the platforms are in `platforms.tsv` |
| `.github/workflows/` | CI, the advisories check, the toolchain image, and the release workflows started by hand |
| `docker/toolchain.Dockerfile` | the image the engine's gates run in |
| `bench/ruby/`, `bench/python/` | the comparison with other libraries, and the memory gate |
| `fixtures/` | small workbooks saved by Excel, one row each in its `README.md` |

## What changes together

"Checked by" is what fails when a place is forgotten. It may not cover every
place in the row, so look at each one yourself.

| Change | Places | Checked by |
| --- | --- | --- |
| add a diagnostic code | `engine/diagnostics/src/code.rs` (and `src/reason/` if it has reasons), its sample in `src/code/tests.rs` and its JSON in `src/code/golden.json`; a `## <code>` section and the `summary` of a page `engine/reference/pages/diagnostics-*.md`, and with the `summary` that page's row in `guide-verifying.md` and its entry in `engine/cli/tests/bin/reference_list.rs` | `engine/diagnostics/src/code/tests.rs`, `engine/reference/src/tests/diagnostics.rs`, `engine/reference/src/tests/guides.rs`, `engine/cli/tests/bin/reference_list.rs` |
| add a write op, or a key of one | in `engine/host/src/write/`: `VALID` in `apply.rs`, the `*_KEYS` of its decoder; in `engine/reference/pages/`: `write-ops-schema.json`, the table of `write-ops.md`, a `## <op>` section in a `write-ops*.md` page | `engine/host/src/write/tests/schema.rs`, `engine/reference/src/tests/write_ops.rs` (both list the ops or keys themselves) |
| add a tag of a cell, or a key of a row | `engine/host/src/rows/`, and in `engine/reference/pages/`: `write-ops-schema.json`, `rows-json.md` | `engine/host/src/write/tests/schema.rs`, for what the Schema has and the decoder does not take; not the other way round |
| an op, a key or a tag, in the SDKs | the op's method in each SDK, [sdk.md](sdk.md) § Writing in an SDK | JS only: `sdk/js/test/opSchema.test.ts`, without the keys of tagged cells and rows |
| change how writing is explained | `engine/reference/pages/guide-writing.md` | `engine/cli/tests/bin/guide_writing.rs` runs its examples |
| add an MCP tool | its file in `engine/mcp/src/tools/`, `TOOLS` in `engine/mcp/src/tools.rs`, its page (below) with the tool in the front matter's `tools` and a `tools/call` example | `engine/mcp/src/tools/tests/pages.rs`, `engine/mcp/src/server/tests/examples.rs` |
| add a reference page | `engine/reference/pages/`, `PAGES` in `engine/reference/src/embed.rs`, the expected list in `engine/cli/tests/bin/reference_list.rs`; for a `guide-*` page also `GUIDES` in `engine/reference/src/skill/files.rs` and the table of `engine/reference/skills/xlsx-graft/SKILL.md` | `engine/reference/src/tests.rs`, `engine/reference/src/tests/guides.rs`, `engine/cli/tests/bin/reference_list.rs` |
| change the C ABI | `engine/capi/src/abi/`, `engine/capi/include/xlsx_graft.h`, `engine/napi/src/call/`, the `capi` file of the Ruby, Python, .NET and Java SDKs, [sdk.md](sdk.md) | `make engine:capi-abi` (the names of the functions, not their arguments), `engine/capi/tests/capi/header.rs` and `layout.rs` (constants and structs) |
| change a key of a result's JSON | `engine/host/src/`, the page of that result in `engine/reference/pages/`, the MCP tool's `outputSchema`, the report file of each SDK, [sdk.md](sdk.md) | `engine/mcp/src/server/tests/examples.rs`, for the pages whose example shows its result; `engine/mcp/src/tools/tests/describe_function/schema.rs`, for `describe_function` |
| add a limit to the policy | `LIMITS` and the table in the header of `engine/host/src/policy/limits.rs`, § Policy of `engine/reference/pages/verify.md`; for a limit of writing also `engine/cli/src/write/help.rs` | `engine/host/src/policy/limits/tests.rs`, not the page |
| add a Rust dependency | `make engine:lock`, `make engine:licenses-write`; for a new license also `engine/deny.toml` and `engine/about.toml` | `make engine:deny`, `make engine:licenses` |
| add a workbook to `fixtures/` | `make fixtures:scrub` first, then its row in `fixtures/README.md` and its entry in `engine/verify/tests/fixtures/expected.rs` | `scripts/check-fixtures.sh`, the tests of `engine/verify` |
| add a step to the publish workflow | `.github/workflows/publish.yml`, the table in `scripts/release/check-publish-workflow.rb` | `make release:dry-run:workflow` |
| change the version | `engine/Cargo.toml` (the workspace's and each path dependency's), and the files `scripts/check-versions.sh` lists, one for each SDK but PHP and Go, which take it from the tag; the projects in `sdk/dotnet/script/` and `sdk/jvm/script/` that install the built package; the lock files that hold the version (`make engine:lock`, `make sdk:lock:ruby`) | `make version:check`; `make sdk:verify` for the projects; the `--locked` gates for `engine/Cargo.lock` |
