# Benchmarks

What reading, verifying, writing and editing a large workbook costs in
memory, with the reading measured against the Ruby xlsx gems, and the writing
and editing against the Ruby xlsx gems and openpyxl, and the limits
`make bench:memory` holds the engine to.

## The claim

Reading a sheet or verifying a workbook holds one row at a time, so the
peak memory does not grow with the row count. One thing does grow: the
shared strings table, which Excel writes for every workbook with text.
The reader keeps its text and its offsets in memory up to 32 MiB
(`sharedStringsSpillBytes`); past that it moves both to a temporary file
and keeps a write buffer of half that size for each in memory. A workbook
whose table passes 32 MiB therefore costs up to about 32 MiB more than a
small one, and no more as it grows.

Writing a sheet's rows holds the same promise: the writer deflates each
row as it is given and keeps the deflated bytes in memory up to 8 MiB
(`part_spill_bytes`) in each of two places (the rows writer and the
package's writer of the zip), and past that moves them to a temporary
file. Writing 1,000,000 rows therefore costs at most about 16 MiB more
than writing 100,000.

Reading the lines of a write session holds a promise too: a `rows` op is
read one row at a time with no JSON value tree, and any other op holds at
most 1,024 values (the line's own object not counted), so what reading a line takes does not grow with the
values the line writes. Measured: the peak of the whole process that writes
the worst ops (lines of nearly 1 MiB, the most a line may take) is
17 MiB (the session verifies the workbook it writes); no ratio to
the size of a line is claimed.

Writing a workbook and verifying it before it is kept (`save_verified_path`
of the host) holds the promise too: the check reads the file written, a row
at a time like `verify`, once the write is done, so the peak is about the
larger of the write's and the verify's, plus the findings it holds (none for
a workbook that passes), not their sum.

## The workbooks

`make fixtures:generate` writes four workbooks into `fixtures/generated/`
(gitignored) with rust_xlsxwriter (`engine/fixtures-gen`). Each has one
sheet with a header row and that many data rows.

| Workbook | Rows | Values | Strings |
| --- | --- | --- | --- |
| `rows-100000.xlsx` | 100,000 | 5 columns: two numbers, a string, a boolean, a date | in the cells (`t="inlineStr"`), no shared strings table |
| `rows-1000000.xlsx` | 1,000,000 | the same | the same |
| `shared-100000.xlsx` | 100,000 | 3 columns: a number and two strings | every string different, in the shared strings table: about 10 MB, under 32 MiB |
| `shared-1000000.xlsx` | 1,000,000 | the same | the same: about 100 MB, past 32 MiB |

The shared books are the unfavourable case for the table: Excel stores a
string that repeats in many cells once, and these strings never repeat. `engine/fixtures-gen`'s
`write_rows_book` and `write_shared_book` say exactly what each holds.

## How it is measured

- **Peak memory** is the maximum resident set size GNU `/usr/bin/time -v`
  reports for the process: the same yardstick for every reader, taken from
  outside it. Each run is a new process. What the reader moved to a
  temporary file, and the page cache of reading the workbook, are not in
  it.
- **Time** is the elapsed (wall clock) time `/usr/bin/time` reports.
- Each pair of a workbook and a reader runs three times. The table shows
  the largest peak memory of the three and the median time.
- In brackets: what the reading adds to loading the reader's library
  alone (`require`, or the CLI's `--version`), measured the same way.
- Every reader takes every value of every row of the first sheet. The
  CLI's `read --format json` writes each row as a JSON line to a file; the
  Ruby readers count the rows and values and print the counts. A run
  counts only when the counts are the workbook's.
- Every run is in a container of 8 GiB without swap, and is stopped after
  30 minutes. A reader that needs more memory is killed and shown as
  `killed past 8 GiB`.

The Ruby SDK rows run in a Ruby process like the gems, so they carry
Ruby's own start and the SDK's loading (22 MiB). The CLI rows are the engine alone,
the same entry point the gate measures.

## Results

Measured on 2026-11-30 11:34 UTC at commit 5d06dec of
[#241](https://github.com/kengos/xlsx-graft/pull/241), the one before this
page was updated, with the change that added the write + self-verify row in
the working tree:

- Machine: Apple M3 Pro, 12 cores, 36 GB
- Docker Desktop 29.8.0, given 6 CPUs and 17.5 GiB; the container is
  aarch64 Linux, `nproc` 6, memory limit 8 GiB
- Ruby 4.0.7 (bookworm)
- rubyXL 3.4.38, roo 4.0.0, creek 2.6.3, xsv 1.4.1,
  simple_xlsx_reader 5.1.0; fiddle 1.1.8, nokogiri 1.19.7, rubyzip 3.7.0
  (`bench/ruby/Gemfile.lock`)

| Reader | rows-100000 | rows-1000000 | shared-100000 | shared-1000000 |
| --- | --- | --- | --- | --- |
| rubyXL | 1250 MiB (+1219) · 20.6 s | killed past 8 GiB | 982 MiB (+951) · 14.4 s | killed past 8 GiB |
| Roo | 105 MiB (+68) · 9.3 s | 108 MiB (+71) · 73.0 s | 300 MiB (+263) · 4.8 s | 2023 MiB (+1986) · 120.0 s |
| Creek | 457 MiB (+428) · 4.6 s | 4179 MiB (+4150) · 65.9 s | 457 MiB (+428) · 12.1 s | 3243 MiB (+3214) · 114.8 s |
| Xsv | 36 MiB (+12) · 5.1 s | 38 MiB (+14) · 56.8 s | 117 MiB (+93) · 5.0 s | 378 MiB (+354) · 74.6 s |
| simple_xlsx_reader | 31 MiB (+4) · 2.4 s | 31 MiB (+4) · 26.1 s | 116 MiB (+89) · 2.1 s | 510 MiB (+483) · 37.9 s |
| xlsx-graft Ruby SDK, read | 26 MiB (+4) · 1.5 s | 27 MiB (+5) · 12.9 s | 36 MiB (+14) · 1.0 s | 55 MiB (+33) · 15.0 s |
| xlsx-graft Ruby SDK, verify | 23 MiB (+1) · 0.6 s | 23 MiB (+1) · 4.6 s | 23 MiB (+1) · 0.5 s | 23 MiB (+1) · 5.3 s |
| xlsx-graft CLI, read | 3 MiB (+0) · 0.5 s | 3 MiB (+0) · 4.8 s | 13 MiB (+10) · 0.4 s | 35 MiB (+32) · 5.8 s |
| xlsx-graft CLI, verify | 4 MiB (+1) · 0.7 s | 4 MiB (+1) · 4.4 s | 4 MiB (+1) · 0.5 s | 4 MiB (+1) · 4.9 s |

| Library | Loading |
| --- | --- |
| rubyXL | 31 MiB · 0.1 s |
| Roo | 37 MiB · 0.2 s |
| Creek | 29 MiB · 0.1 s |
| Xsv | 24 MiB · 0.1 s |
| simple_xlsx_reader | 27 MiB · 0.1 s |
| xlsx-graft Ruby SDK | 22 MiB · 0.1 s |
| xlsx-graft CLI | 3 MiB · 0.0 s |

Verify has no column for the gems: none of them verifies a workbook.
The gems' figures move by up to a few hundred MiB between runs on the
same machine (their garbage collector decides when memory goes back); the
xlsx-graft figures move by a few MiB.

On GitHub's `ubuntu-latest` runner (x86_64, 2026-11-30), the CLI's `read`
took 14 and 36 MiB on `shared-100000` and `shared-1000000`, and `verify`
4 and 4 MiB. CI's runners vary in speed, so its times are not shown.

## Writing and editing against other libraries

What writing the rows of `shared-<n>` and editing one cell of `shared-<n>.xlsx`
cost with the Ruby and Python libraries and with the CLI.

**What each run writes or edits.** Every writer writes the rows of
`shared-<n>`: a header row, then `<n>` rows of one number and two strings of
about 48 bytes that differ in every row. Every editor opens
`shared-<n>.xlsx`, sets column A of row `<n>` / 2 + 1 of the sheet `Data` to
-1, and saves the workbook to another file. All of them write into
`fixtures/generated/written/` as `<book>-<reader>.xlsx`.

**How each library is used.**

- rubyXL writes with `RubyXL::Workbook` and its default options: the library
  has no way to stream rows, so it keeps every cell until it saves. For the edit it calls
  `RubyXL::Parser.parse` and `change_contents`.
- caxlsx writes with `Axlsx::Package` and its default options
  (`use_shared_strings` false): it keeps every
  row until it serializes.
- fast_excel writes with `constant_memory: true`, which streams each row.
- openpyxl writes with `Workbook(write_only=True)` and lxml installed. For the
  edit it calls `load_workbook`, which loads the whole workbook (a workbook
  opened with `read_only=True` cannot be saved).
- The CLI writes with `xlsx-graft write --output FILE` and reads the NDJSON of
  the rows (`shared-<n>.ndjson`, which `fixtures-gen shared-ops` wrote before
  the run) from its standard input. For the edit it runs
  `xlsx-graft write shared-<n>.xlsx --output FILE` with the NDJSON of an open,
  a cell and a save (`shared-<n>-edit.ndjson`). The CLI's time includes
  reading and parsing the NDJSON it reads from its standard input and verifying the workbook it wrote before
  it puts the file in place (the CLI's `write` has no option that skips the
  verification). The libraries make their values inside the process, and none
  of them verifies what it wrote.

A run counts when its exit status is 0 and its last output line is what the
reader must print: for a library, the path of the file it wrote; for the CLI,
a JSON report with `ok: true`. That the workbooks hold the right values is
checked by `make bench:try`, which runs the same commands on a workbook of 10
rows and compares every value of every row, read back with the CLI's `read`,
with the expected one.

Measured on 2026-12-22 between 09:46 and 10:05 UTC, on commit f2f1047, with
the change that added the writing and editing tables in the working tree:

- Machine: Apple M3 Pro; Docker Desktop 29.8.0, given 6 CPUs and 17.5 GiB; the
  container is aarch64 Linux, `nproc` 6, memory limit 8 GiB
- Ruby 4.0.7; rubyXL 3.4.38, caxlsx 4.5.0, fast_excel 0.6.1
  (`bench/ruby/Gemfile.lock`)
- Python 3.11.2 (Debian bookworm); openpyxl 3.1.5, lxml 6.2.1, et-xmlfile 2.0.0
  (`bench/python/requirements.txt`)
- Docker's load: `docker stats` before the run showed a container of another
  job at 200% CPU (of 600%) and, after it, at 512%; the six other containers
  used between 0% and 5%. The times may be longer for the other job's load; the peak memory is
  not affected by it.

Writing:

| Reader | shared-100000 | shared-1000000 |
| --- | --- | --- |
| rubyXL, write | 949 MiB (+918) · 12.1 s | killed past 8 GiB |
| caxlsx, write | 121 MiB (+89) · 2.2 s | 948 MiB (+916) · 25.8 s |
| fast_excel, write (constant_memory) | 27 MiB (+2) · 0.6 s | 27 MiB (+2) · 4.8 s |
| openpyxl, write (write_only) | 28 MiB (+1) · 1.6 s | 27 MiB (+0) · 12.8 s |
| xlsx-graft CLI, write + self-verify | 9 MiB (+6) · 0.8 s | 15 MiB (+12) · 6.8 s |

Editing:

| Reader | shared-100000 | shared-1000000 |
| --- | --- | --- |
| rubyXL, edit | 1133 MiB (+1102) · 25.3 s | killed past 8 GiB |
| openpyxl, edit | 206 MiB (+179) · 3.5 s | 1855 MiB (+1828) · 38.0 s |
| xlsx-graft CLI, edit + self-verify | 8 MiB (+5) · 1.7 s | 14 MiB (+11) · 15.2 s |

| Library | Loading |
| --- | --- |
| rubyXL, write.rb | 31 MiB · 0.2 s |
| caxlsx, write.rb | 32 MiB · 0.1 s |
| fast_excel, write.rb | 25 MiB · 0.1 s |
| openpyxl, write.py | 27 MiB · 0.1 s |
| xlsx-graft CLI | 3 MiB · 0.0 s |
| rubyXL, edit.rb | 31 MiB · 0.1 s |
| openpyxl, edit.py | 27 MiB · 0.1 s |

How to read it: the memory of fast_excel in `constant_memory` mode and of
openpyxl in `write_only` mode does not grow with the rows (27 to 28 MiB on both
sizes), and the CLI's write takes 9 MiB on 100,000 rows and 15 MiB on
1,000,000 rows, including the verification of the workbook it wrote. rubyXL and
caxlsx keep the rows until they save, so their memory grows with the rows, and
rubyXL is killed past 8 GiB on 1,000,000 rows. In the edit, rubyXL and
openpyxl read the whole workbook, so their memory grows with the rows too
(rubyXL is killed past 8 GiB on 1,000,000 rows); the CLI's edit takes 8 MiB on
100,000 rows and 14 MiB on 1,000,000 rows, of which 5 and 11 MiB are its own
(the rest is the CLI's loading).

## The gate: `make bench:memory`

`make bench:memory` is a member of `make verify` and a job of CI. It
runs the CLI's `read` and `verify` on `shared-100000.xlsx` and
`shared-1000000.xlsx`, and the CLI's `write` of the same rows, which writes a
new workbook (`cli_write`) and edits the shared workbook (`cli_edit`), three
runs each, in the same container and with the same yardstick as the table, and
checks peak memory, never time (a run that fails, that reads the wrong number
of rows, or whose report does not say `"ok": true` fails it too). `cli_write` and `cli_edit` are the runs of the
section "Writing and editing against other libraries": they read the NDJSON of
`shared-ops` from their standard input and verify what they write.
For each of `cli_read`, `cli_verify`, `cli_write` and `cli_edit`:

1. The peak on `shared-1000000.xlsx` is at most **64 MiB** for `cli_read` and
   `cli_verify`, **32 MiB** for `cli_write` (`BENCH_MEMORY_WRITE_PEAK_MIB`) and
   **32 MiB** for `cli_edit` (`BENCH_MEMORY_EDIT_PEAK_MIB`).
2. The peak on `shared-1000000.xlsx` is at most the peak on
   `shared-100000.xlsx` plus **32 MiB**, the size the shared strings
   table may reach before it moves to a temporary file. Ten times the rows
   may not cost ten times the memory.

The worst ops are the `ops-worst` book: `ops-worst` of `engine/fixtures-gen`
writes NDJSON of `create`, 8 sheets and, on each, lines of nearly 1 MiB (the
most a line may take): rows with no cell, rows of 16,384 tagged cells, a row
of cells of strings of 32,767 characters written as `\uXXXX` escapes, rows of
16,384 cells that are each the string `"a"` written as an escape, and the
declaration of 16,384 columns; then a `style` with a number format and a
`setDefinedName` with a formula, each of nearly 1 MiB, and `save`; it also
writes `ops-worst-policy.json`, the default policy but for `maxFormulaBytes`,
raised to 1 MiB (the formula of the defined name is nearly 1 MiB). The CLI's
`write --policy ops-worst-policy.json --output FILE` runs the session from its
standard input with the default limits (three runs; it fails unless its report
says `ok`). The session verifies the workbook it writes. Measured on
2026-12-23 in the same container: 17 MiB here and 18 MiB on CI (about 42 MiB
of NDJSON); the same session run by the engine's `write_path` directly measured
17 MiB on 2026-12-15.

For the CLI's write session of the worst ops the peak is at most
**32 MiB** (`BENCH_MEMORY_OPS_PEAK_MIB`): the larger of 17 MiB here and
18 MiB on CI, times 1.5 (27), rounded up to a multiple of 16 MiB. A reader that built a tree of each line would take
dozens of times the line (about 99 MB for one line of `{"":0},`), far past it.
The input has no non-rows op of 1,024 values: the `Value` of such an op holds
at most 1,025 nodes and the strings of a line of at most 1 MiB, and the
`style` and `setDefinedName` lines measured above already build a `Value` of
nearly 1 MiB of strings, so the 1,024 nodes more are not measured apart.

A session holds the links of its `hyperlink` ops and the notes of its `note` ops
until it saves, and the verification of the workbook it writes reads the
relationship of each link, so the memory of a session grows with them. That is
measured apart, so that the limit above stays the one of reading lines:
`ops-worst` also writes `links-worst.ndjson`, `create`, a sheet, 65,530
`hyperlink` ops (the most a session adds) to URLs of 80 bytes, which take nearly
the 15 MiB the links and notes of a session may take, and `save`. The CLI's
`write` runs it in the same way, as `cli_links` (three runs). Measured on
2027-01-01 in the same container, on Linux with 4 CPUs: 47 MiB. The peak is at
most **80 MiB** (`BENCH_MEMORY_LINKS_PEAK_MIB`): 47 MiB times 1.5 (70.5),
rounded up to a multiple of 16 MiB. The same links added to the session of the
worst ops made its peak 54 MiB.

`ops-worst` writes `notes-worst.ndjson` too: `create`, a sheet, 65,536 `note` ops
(the most a session adds), each with a text and an author of 40 bytes that no
other has, which take the 15 MiB, and `save`. The CLI's `write` runs it as
`cli_notes` (three runs). Measured on 2027-01-01 on the same machine: 35 MiB. The
peak is at most **64 MiB** (`BENCH_MEMORY_NOTES_PEAK_MIB`): 35 MiB times 1.5 (52.5),
rounded up to a multiple of 16 MiB. The same notes added to the session of the
worst ops made its peak 42 MiB. A session of the most links with as many notes as
the 15 MiB then leave (23,000), and one of the most notes with as many links
(23,000), peaked at 46 and 43 MiB, under the 47 MiB of the most links alone, so
they are not measured apart.

How the limits were chosen. The figures of the CLI's write, edit and write
session of the worst ops were taken by `make bench:memory` on 2026-12-23,
here (Apple M3 Pro, Docker given 6 CPUs, while containers of other jobs used
200% to 500% of them, which lengthens the times but not the peaks) and on CI
(`ubuntu-latest`, the `bench:memory` job of the pull request that added the
edit's limit):

- 64 MiB: the larger of the CLI's `read` on `shared-1000000.xlsx` here
  (35 MiB) and on CI (36 MiB), times 1.5, rounded up to a multiple of
  16 MiB. The 1.5 absorbs what moves between machines (glibc's malloc
  arenas follow the core count).
- 32 MiB for the growth: the default `sharedStringsSpillBytes`. Today the
  growth is 22 MiB for `read` and none for `verify`.
- 32 MiB for the write's peak: the larger of the CLI's write on
  `shared-1000000` here (15 MiB) and on CI (17 MiB), times 1.5 (25.5),
  rounded up to a multiple of 16 MiB, the way the 64 MiB was. The
  CLI's write verifies the workbook it wrote, and adds no peak of its own:
  the check runs once the write is done, and the verify's peak (5 MiB here,
  6 MiB on CI) is under the write's.
- 32 MiB for the edit's peak: the larger of the CLI's edit on
  `shared-1000000` here (13 MiB) and on CI (15 MiB), times 1.5 (22.5),
  rounded up to a multiple of 16 MiB.
- 32 MiB for the write's and the edit's growth, the same limit as the read's:
  the rows writer and the zip writer each keep up to `part_spill_bytes`
  (8 MiB) of deflated bytes in memory before they move to a temporary file,
  so 16 MiB is what the rows may add, and 32 MiB leaves room as it does for
  the read. Today the growth is 6 MiB for the write and 5 MiB for the edit
  here, and 7 and 6 MiB on CI.

The gate does not cover the Ruby SDK or the other SDKs (the value
conversion of each language), the gems, or time. A limit changes only
with this page: measure the table again, and give the reason in the pull
request that changes it.

## Reproducing

All three run in Docker; none needs Ruby or Rust on the host.

1. `make fixtures:generate` writes the four workbooks (about 15 seconds;
   the targets below run it first themselves).
2. `make bench:compare` measures every reader on every workbook, and writes
   `dist/bench/compare.md` (the tables above) and `dist/bench/compare.json`
   (every run). It takes about half an hour,
   most of it the gems on 1,000,000 rows, and the writers and editors of the
   section "Writing and editing against other libraries" take about 20
   minutes more (measured on 2026-12-22). It is not a gate: its figures
   change with the machine and the day.
3. `make bench:memory` runs the gate: one PASS or FAIL line, the figures
   in `dist/bench/memory.md` and, without `V=1`, `.make-logs/bench_memory.log`.

`make bench:cli` measures the CLI alone on the four workbooks, its write
session of the worst ops (`cli_ops`), and the CLI's write and edit of the two
shared workbooks (`cli_write`, `cli_edit`), for a machine where the gems are
not wanted.

`make bench:compare` also measures the writers and editors of the section
"Writing and editing against other libraries" (rubyXL, caxlsx, fast_excel and
openpyxl, and the CLI's `write`); `bench:cli` measures only the CLI's write and
edit of them. `BENCH_READERS` keeps only the readers it names, for example
`make bench:compare BENCH_READERS=rubyxl_write,caxlsx_write,fast_excel_write,openpyxl_write,cli_write,rubyxl_edit,openpyxl_edit,cli_edit`
for that section's tables alone (the names are in `bench/ruby/plan.rb`).
`make bench:try` runs each of those writers and editors once on a workbook of
10 rows and checks every value of what it wrote, and runs the loading alone
of each of the six libraries (their script with `--require-only`); it prints a
line for each and is not a gate.
