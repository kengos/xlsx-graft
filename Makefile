# xlsx-graft local gates.
#
# THESE ARE THE ONLY SANCTIONED WAYS TO CHECK ANYTHING. Do not invent an
# equivalent (a hand-typed `docker run … cargo test`); if what you need is
# missing, add a target here.   Full inventory: make help
#
# Every name is <scope>:<job>, outside-in. Each job has exactly ONE name; add
# V=1 to any of them for the raw output instead of the PASS/FAIL line.
#
#   Is it correct?            one PASS/FAIL line, non-zero exit on FAIL, log kept
#     make verify               the whole bar: every scope's verify (today
#                               engine:verify and sdk:verify),
#                               release:dry-run and bench:memory, every SDK on
#                               every line it supports
#     make verify LATEST=1      the same, each SDK on its latest line only
#     make version:check        the crates' path dependencies and the SDK
#                               manifests carry the workspace's version (no
#                               Docker)
#     make bench:memory         the CLI's read, verify and write (a new
#                               workbook and an edit of the shared one) on the
#                               generated shared-100000.xlsx and
#                               shared-1000000.xlsx, in Docker: the peak memory
#                               on 1,000,000 rows is at most 64 MiB (read,
#                               verify), 32 MiB (writing a new workbook) or
#                               32 MiB (editing) and at most the peak on
#                               100,000 rows plus 32 MiB; and
#                               the CLI's write session of the worst ops (lines
#                               of nearly 1 MiB), whose peak is at most 32 MiB
#                               (docs/benchmarks.md)
#     make release:dry-run      version:check and each registry's dry run (the
#                               registry's own package checks and the license
#                               files in each package); nothing is published;
#                               one target per registry: release:dry-run:crates,
#                               :rubygems, :pypi, :nuget, :maven, :npm,
#                               :packagist, :go, and :workflow (the publish
#                               workflow starts only by hand)
#     make engine:verify        engine: budget + toolchain pins + fixtures/
#                               (README rows, only workbooks, the README
#                               and AppleScripts and no links, allowed
#                               parts, account fields and HyperlinkBase
#                               empty or absent, no absPath,
#                               alternateUrls, refreshedBy, fileSharing,
#                               securityDescriptor or home folder paths,
#                               external targets file names, Office
#                               Script list placeholder, VBA project only
#                               macro.xlsm's reviewed one, the one part
#                               allowed a home folder path) + cargo deny
#                               (licenses, bans, sources) + the committed
#                               THIRD-PARTY-LICENSES is what cargo-about
#                               writes, NOTICE files of the dependencies
#                               included + fmt + clippy + tests at 100% line
#                               coverage + doctests + C ABI symbols, in the
#                               pinned toolchain image
#     make sdk:verify           every SDK, every line it supports (LATEST=1)
#     make sdk:verify:ruby      the Ruby SDK on every supported line (LATEST=1,
#                               or RUBY_VER=<line> for one): rubocop + rspec at
#                               100% line coverage + the gem built, installed
#                               and loaded
#     make sdk:verify:python    the Python SDK on every supported line (LATEST=1,
#                               or PYTHON_VER=<line> for one): ruff + mypy
#                               --strict + pytest at 100% line coverage + the
#                               wheel built, installed and loaded
#     make sdk:verify:dotnet    the .NET SDK on every supported line (LATEST=1,
#                               or DOTNET_VER=<line> for one): dotnet format +
#                               analyzers + xUnit at 100% line coverage + the
#                               nupkg packed, installed and loaded
#     make sdk:verify:jvm       the Java SDK on every supported line (LATEST=1,
#                               or JVM_VER=<line> for one): Spotless + javac
#                               lint + javadoc + JUnit at 100% line coverage +
#                               the jar published, installed and loaded, both
#                               on the line's JVM
#     make sdk:verify:js        the JS SDK on every supported line (LATEST=1, or
#                               JS_VER=<line> for one): Biome + tsc + Vitest at
#                               100% line coverage + the npm package packed,
#                               installed and loaded, against the Node.js addon
#     make sdk:verify:php       the PHP SDK on every supported line (LATEST=1,
#                               or PHP_VER=<line> for one): php-cs-fixer +
#                               PHPStan + PHPUnit at 100% line coverage + the
#                               package archived, installed and loaded, against
#                               the CLI
#     make sdk:verify:go        the Go SDK on every supported line (LATEST=1, or
#                               GO_VER=<line> for one): gofmt + go vet +
#                               golangci-lint + go test -race at 100% statement
#                               coverage + the module copied, built and run,
#                               against the CLI
#
#   Faster slices while iterating
#     make engine:budget        make engine:fmt         make engine:clippy
#     make engine:lint          make engine:test [P=<crate>] [F=<filter>]
#     make engine:coverage      make engine:capi-abi
#     make engine:deny          make engine:licenses
#     make sdk:lint[:<lang>]    make sdk:test[:<lang>]  (LATEST=1 for both;
#                               <lang> is ruby, python, dotnet, jvm, js,
#                               php or go)
#     make <any>:<job> V=1      the same run, verbose, for debugging a failure
#     make quiet T=<target>     the PASS/FAIL treatment for anything else
#
#   Not in verify: what they check is not fixed by the commit alone
#   (advisories changes with the day, mutants with BASE and the working tree)
#     make engine:advisories    the RustSec security advisories against
#                               engine/Cargo.lock; downloads the database.
#                               .github/workflows/advisories.yml runs it on a
#                               change of the lockfile and weekly (not required)
#     make engine:mutants [BASE=<rev>] [MUTANTS_JOBS=<n>]
#                               cargo-mutants over the engine/ .rs change since
#                               BASE (default origin/main; git fetch it first),
#                               the working tree included (git add -N a new
#                               file); run it by hand once the review comments
#                               on the code are addressed, before the tests
#                               are reviewed (MUTANTS_JOBS mutants at a time,
#                               default 2). The `Error N` in the log says why
#                               it failed (1: a check of the recipe; 2, 3, 4:
#                               cargo-mutants' missed, timeout, baseline; see
#                               mk/engine/mutants.mk). Surviving mutants:
#                               engine/target/mutants/mutants.out/missed.txt
#
#   Build for the SDKs, and build the MCP server that a person registers with
#   an MCP client by hand (capi-lib proves only what its symbol check says,
#   napi only that the addon builds, cli-bin only that the CLI prints the
#   workspace version, mcp-bin only that the server answers `initialize`
#   with its name and the workspace version)
#     make engine:capi-lib      the release C ABI library, for the Docker host's
#                               arch, into dist/capi/local/ (gitignored)
#     make engine:napi          the release Node.js addon (the C ABI linked in),
#                               for the Docker host's arch, into
#                               dist/napi/local/xlsx_graft.node (gitignored)
#     make engine:cli-bin       the release CLI, for the Docker host's arch,
#                               into dist/cli/local/xlsx-graft (gitignored)
#     make engine:mcp-bin       the release MCP server, for the Docker host's
#                               arch, into dist/mcp/local/xlsx-graft-mcp
#                               (gitignored; a Linux executable, which a
#                               macOS host runs with docker run)
#
#   Release packages (not in verify: the engine of five platforms is built on
#   five runners; nothing here publishes; .github/workflows/release-artifacts.yml
#   runs them by hand)
#     make release:matrix       the platforms and their runners, as JSON
#                               (scripts/release/platforms.tsv)
#     make release:native       the engine of the Docker host's platform (C ABI
#                               library, Node.js addon, CLI) into
#                               dist/release/native/<slug>/ (gitignored)
#     make release:assemble     the gems, wheels and CLI archives into
#                               dist/release/packages/, what each holds
#                               checked, and the host's platform loaded;
#                               RELEASE_PLATFORMS=<slug>... narrows it to those
#                               platforms
#
#   Apply fixes
#     make engine:format        rustfmt
#     make engine:licenses-write
#                               write THIRD-PARTY-LICENSES from
#                               engine/Cargo.lock (cargo-about; then: git add
#                               THIRD-PARTY-LICENSES)
#     make sdk:format:jvm       google-java-format, through Spotless, on sdk/jvm
#     make sdk:format:js        Biome's format and safe fixes, on sdk/js
#     make sdk:format:php       php-cs-fixer's fixes, on sdk/php
#     make sdk:format:go        gofmt, on sdk/go
#     make engine:lock          re-resolve engine/Cargo.lock after a manifest
#                               edit — every gate is --locked and refuses until
#                               you do (then: git add engine/Cargo.lock)
#     make engine:update        same, but BUMP within the manifest's ranges
#     make sdk:lock:ruby        re-resolve sdk/ruby/Gemfile.lock after a Gemfile
#                               or gemspec edit (then: git add it)
#     make sdk:lock:python      re-resolve sdk/python/uv.lock after a
#                               pyproject.toml edit (then: git add it)
#     make sdk:lock:dotnet      re-resolve sdk/dotnet's packages.lock.json files
#                               after a csproj edit (then: git add them)
#     make sdk:lock:jvm         re-resolve sdk/jvm's gradle.lockfile and
#                               buildscript-gradle.lockfile after a Gradle build
#                               file edit (then: git add them)
#     make sdk:lock:js          re-resolve sdk/js/pnpm-lock.yaml after a
#                               package.json edit (then: git add it)
#     make sdk:lock:php         re-resolve sdk/php/composer.lock after a
#                               composer.json edit (then: git add it)
#     make sdk:lock:go          re-resolve sdk/go's go.mod files and
#                               tools/go.sum after a go.mod edit (then: git
#                               add sdk/go)
#     make bench:lock           re-resolve bench/ruby/Gemfile.lock and
#                               bench/python/requirements.txt after a Gemfile
#                               or requirements.in edit (then: git add them)
#
#   Open in Excel for Mac (on the host, not in Docker; not a gate, not in
#   verify, never in CI)
#     make excel:check F='<xlsx>...' [CELLS='Sheet1!A1:C3']
#                      [ROWS='Sheet1!1,2,3,100'] [OUT=<file>]
#                               open a copy of each workbook in Excel, record
#                               every dialog (a repair prompt included), the
#                               displayed text of CELLS and the height in
#                               points of the ROWS rows, close the copy
#                               without saving, and print JSON
#                               (scripts/excel-check)
#     make excel:save-formulas FORMULAS=<file> [OUT=<file>]
#                               have Excel set each `<cell> <formula>` line of
#                               the file in a new workbook, save it as .xlsx,
#                               and print the saved <f> of each cell as JSON
#                               (scripts/excel-formulas)
#     make fixtures:scrub F='<xlsx>...'
#                               remove the account's name and the local paths
#                               Excel saves in each workbook, in place, before
#                               it goes into fixtures/ (scripts/fixtures-scrub)
#
#   Generate workbooks (in Docker; not a gate, not in verify)
#     make fixtures:generate    write rows-100000.xlsx, rows-1000000.xlsx,
#                               shared-100000.xlsx and shared-1000000.xlsx
#                               into fixtures/generated/ (gitignored) with
#                               rust_xlsxwriter (engine/fixtures-gen)
#     make fixtures:repack      write each workbook of fixtures/ again with the
#                               engine's writer into
#                               fixtures/generated/repacked/ (gitignored): as
#                               <name>, its entries copied as they are, and as
#                               <stem>-app.<ext>, with the Application in
#                               docProps/app.xml rewritten; then, on a Mac,
#                               make excel:check F='fixtures/generated/repacked/*'
#                               tells whether Excel opens them without a repair
#                               (engine/fixtures-gen repack)
#     make fixtures:cells       write cells-1900.xlsx, cells-1900-strict.xlsx
#                               and cells-1904.xlsx into
#                               fixtures/generated/cells/ (gitignored) with
#                               the engine's cell writer: a row for each kind
#                               of value (strings, numbers, booleans, error
#                               values, dates and times, shared strings);
#                               then, on a Mac,
#                               make excel:check F='fixtures/generated/cells/*.xlsx'
#                               tells whether Excel opens them without a repair
#                               (engine/fixtures-gen cells)
#     make fixtures:styles      write each workbook of fixtures/ again with a cell
#                               format of engine/style's StylesEdit on each of
#                               A1 to A18 of its first worksheet into
#                               fixtures/generated/styles/ (gitignored); then,
#                               on a Mac, make excel:check
#                               F='fixtures/generated/styles/*' tells whether
#                               Excel opens them without a repair
#                               (engine/fixtures-gen styles)
#     make fixtures:structure   write each workbook of fixtures/ twice with
#                               engine/write's StructureEdit, into
#                               fixtures/generated/structure/ (gitignored):
#                               <stem>-rename (first sheet renamed, a sheet
#                               added first, the last sheet moved, a defined
#                               name set) and <stem>-delete (a sheet added
#                               last, the first sheet deleted); prints the
#                               references kept as they were; then, on a Mac,
#                               make excel:check
#                               F='fixtures/generated/structure/*' tells
#                               whether Excel opens them without a repair
#                               (engine/fixtures-gen structure)
#     make fixtures:layout      write each workbook of fixtures/ with engine/
#                               write's SheetEdit on its first sheet (cells
#                               merged, column widths and row heights, panes
#                               frozen, a password protection) and
#                               StructureEdit on its sheets (the last active,
#                               the second hidden, the third very hidden),
#                               into fixtures/generated/layout/ (gitignored);
#                               prints the edits the engine refused; then, on
#                               a Mac, make excel:check
#                               F='fixtures/generated/layout/*' tells whether
#                               Excel opens them without a repair
#                               (engine/fixtures-gen layout)
#     make fixtures:blank       write blank.xlsx (engine/write's built-in blank
#                               workbook as it is), blank-created.xlsx (a
#                               workbook made from it by the create procedure:
#                               a first sheet Sheet1 with values, a second
#                               sheet Data), blank-font.xlsx (the same with the
#                               font Yu Gothic 11 and no sheetFormatPr, so
#                               Excel computes the row height from the font),
#                               blank-row-height.xlsx (Yu Gothic 11 and the
#                               row height 20), blank-styled.xlsx (a styles
#                               part of StylesEdit::blank as xl/styles2.xml
#                               with a cell format, and core properties dates)
#                               and blank-modified.xlsx (that workbook with its
#                               modified date written anew) into
#                               fixtures/generated/blank/ (gitignored); then,
#                               on a Mac, make excel:check
#                               F='fixtures/generated/blank/*' tells whether
#                               Excel opens them without a repair
#                               (engine/fixtures-gen blank)
#     make fixtures:ops         write the workbooks of the write sessions of
#                               engine/host into fixtures/generated/ops/
#                               (gitignored): ops-create.xlsx (create, addSheet
#                               Sheet1 and save with created and modified
#                               dates, a workbook of one empty sheet with a
#                               docProps/core.xml),
#                               ops-create-font.xlsx (the same with the font
#                               Yu Gothic 11 and the row height 20),
#                               ops-sheets.xlsx (create, the sheet ops and a
#                               style declaration), ops-rows.xlsx (create, two
#                               sheets, styles, and rows, cell, merge,
#                               columnWidth, freezePanes and protectSheet ops
#                               on one of them), ops-auto-filter.xlsx (create,
#                               two sheets of rows with an autoFilter on
#                               each, one renamed), ops-add-table.xlsx
#                               (create, three tables on two sheets, one
#                               whose rows are written after it, and a
#                               formula that names it), ops-links.xlsx
#                               (create, links to URLs, cells and a defined
#                               name on one of two sheets, the other renamed
#                               after them), ops-notes.xlsx (create, notes on
#                               two sheets, one of them of narrow columns),
#                               and for each workbook of
#                               fixtures/ <stem>-opened.<ext> (open and save
#                               with a new modified date),
#                               <stem>-sheets.<ext> (open, a sheet added at
#                               position 1, a defined name, the sheet made
#                               active, and save) and <stem>-rows.<ext> (open,
#                               a sheet with rows added at position 1, and
#                               save) and <stem>-layout.<ext> (open, then on
#                               its first worksheet merge, unmerge,
#                               columnWidth, rowHeight, freezePanes and
#                               protectSheet ops, and save),
#                               <stem>-formulas.<ext> (open, a sheet added at
#                               position 1, rows and cell ops of formulas, and
#                               save), <stem>-cells.<ext> (open, two style
#                               declarations, cell ops of a style alone, of
#                               values and of formulas, and save),
#                               <stem>-append.<ext> (open, cell ops, a merge
#                               that clears values, two appendRows ops, and
#                               save), <stem>-table.<ext> (open, an addTable on
#                               its first worksheet, the cells below its
#                               header, and save), <stem>-links.<ext> (open,
#                               two hyperlink ops on its first worksheet, and
#                               save), <stem>-notes.<ext> (open, two note ops
#                               on its first worksheet, and save),
#                               chart-replace.xlsx (chart.xlsx:
#                               open, a replaceRows op on its first
#                               worksheet, and save), pivot-ops.xlsx
#                               (pivot.xlsx: open, cell ops of numbers in
#                               the body of the table of its sheet Data and
#                               of a style alone on a header cell, and save;
#                               its pivot cache is set to refresh on load),
#                               pivot-follow.xlsx (pivot.xlsx: open, an
#                               appendRows op under that table, which covers
#                               the rows, and save) and pivot-reorder.xlsx
#                               (pivot.xlsx: open, a replaceRows op with the
#                               columns of that table in another order, and
#                               save); then, on a Mac,
#                               make excel:check
#                               F='fixtures/generated/ops/*' tells whether
#                               Excel opens them without a repair
#                               (engine/fixtures-gen ops)
#     make fixtures:rows        write rows-added.xlsx and rows-replaced.xlsx into
#                               fixtures/generated/rows/ (gitignored).
#                               rows-added.xlsx is made from the built-in blank
#                               workbook: its first sheet Rows is a
#                               NewWorksheet of 5,000 rows (strings, numbers,
#                               booleans, error values, dates and times, a
#                               format-only cell, every 500th row 30 points
#                               high; column widths, a frozen row, merged
#                               cells, a protection), its second sheet Empty has
#                               none. rows-replaced.xlsx is chart.xlsx with the
#                               rows of its sheet replaced by SheetEdit's
#                               replace_rows with the same 5,000 rows and a
#                               last row of a height and no cell, with column
#                               widths and a frozen row. Then, on a Mac,
#                               make excel:check
#                               F='fixtures/generated/rows/*' tells whether
#                               Excel opens the workbooks without a repair
#                               (engine/fixtures-gen rows)
#     make fixtures:row-height  write eleven workbooks into
#                               fixtures/generated/row-height/ (gitignored):
#                               the same two rows of Sheet1 (row 2 with a
#                               height) under different fonts, sheetFormatPr
#                               and x14ac:dyDescent, and with a sheetViews in
#                               the last one only. Then, on a Mac,
#                               make excel:check
#                               F='fixtures/generated/row-height/*'
#                               ROWS='Sheet1!1,2,3,100' prints the row
#                               heights Excel shows
#                               (engine/fixtures-gen row-height)
#     make fixtures:cells-edit  write each workbook of fixtures/ with engine/
#                               write's SheetEdit on its first sheet (values
#                               written over cells, cells and a row it lacks,
#                               a merged range with its hidden values cleared,
#                               three rows appended at the end) into
#                               fixtures/generated/cells-edit/ (gitignored);
#                               no value is written over a formula's cell, and
#                               no cell in the range of a table is written
#                               over or cleared; prints the edits that
#                               were not made as said (fewer than five cells
#                               to write over, no cell format 0 because A1 is
#                               in a table, the tables not known, a merge
#                               made at the second range or at none); from
#                               pivot.xlsx it also writes pivot-refresh.xlsx
#                               (numbers in B2 to B5 of its sheet Data and
#                               the pivot cache set to refresh on load,
#                               engine/write's PivotRefresh); then, on a
#                               Mac, make excel:check
#                               F='fixtures/generated/cells-edit/*' tells
#                               whether Excel opens them without a repair
#                               (engine/fixtures-gen cells-edit)
#     make fixtures:formulas    write each workbook of fixtures/ twice, with
#                               twelve formulas in AA2000 to AA2011 of its
#                               first worksheet (engine/write's formula
#                               prepare, SheetEdit and the dynamic array
#                               metadata; calculated when Excel opens it,
#                               StructureEdit::recalculate_on_load) as
#                               <stem>-formulas.<ext>, and that workbook with
#                               the cached values of every worksheet removed
#                               and xlsx-graft as its Application as
#                               <stem>-other-apps.<ext>, and the same two from
#                               a workbook made from the built-in blank one
#                               (formulas-new.xlsx and
#                               formulas-new-other-apps.xlsx), into
#                               fixtures/generated/formulas/ (gitignored); on a
#                               Mac, make excel:check
#                               F='fixtures/generated/formulas/*'
#                               CELLS='Sheet1!AA2000:AC2011' shows what Excel
#                               calculates (pivot.xlsx and table.xlsx have
#                               their first sheet Pivot and Data)
#                               (engine/fixtures-gen formulas)
#
#   Benchmarks (in Docker; not a gate, not in verify: the result changes with
#   the machine and the day; the one exception is bench:memory, a gate in
#   verify, under "Is it correct?" and in mk/bench/memory.mk)
#     make bench:compare [BENCH_READERS=a,b]
#                               the four workbooks fixtures:generate writes,
#                               read by rubyXL, Roo, Creek, Xsv, simple_xlsx_reader,
#                               the Ruby SDK and the CLI (and verified by the
#                               last two), and the two shared ones written by
#                               rubyXL, caxlsx, fast_excel, openpyxl and the CLI,
#                               and edited by rubyXL, openpyxl and the
#                               CLI, three runs each in a container of 8
#                               GiB: peak memory and time, written to
#                               dist/bench/compare.json and .md (bench/ruby);
#                               BENCH_READERS (reader names of
#                               bench/ruby/plan.rb) keeps only those readers
#     make bench:cli [BENCH_READERS=a,b]
#                               the same for the CLI alone, into
#                               dist/bench/cli.json and .md
#     make bench:try [BENCH_TRY_ROWS=10]
#                               every writer (rubyXL, caxlsx, fast_excel,
#                               openpyxl, the CLI) and editor (rubyXL,
#                               openpyxl, the CLI), run as compare.rb runs it,
#                               once on a small workbook, every value of each
#                               result read back with the CLI: a line PASS
#                               or FAIL for each, one for the loading of each
#                               library alone, and one for whether openpyxl
#                               has lxml (bench/ruby/try.rb)
#
#   Housekeeping (removes things, proves nothing)
#     make clean:all            this tree's engine/target, lcov.info, dist/,
#                               sdk/ruby/coverage/ and .make-logs/ (incl. a
#                               stale gate lock)
#     make docker:clean:all     stopped gate containers, the cargo download
#                               cache volume (and the per-Rust-version volumes
#                               of the layout before the toolchain image), every
#                               pin of the toolchain image, the SDK gate images
#                               and the benchmark image.
#                               Safe at any time: the next gate pulls the image,
#                               downloads the crates again, and builds nothing
#                               but the engine, the SDK gate images and the
#                               benchmark image
#
#   Where did it break?
#     cat .make-logs/last-error.log    always the last failed gate (not under
#                                      V=1, not the fix-applying targets)
#
#   What makes these trustworthy — do not defeat it:
#     * NEVER wrap a gate in a pipe, in `; echo $?`, or in `make -n`. A pipe
#       reports the LAST command's status, so it exits 0 over a red gate.
#
# The host has no Rust toolchain: every gate runs inside Docker, in a pinned
# image that already holds everything the gates run (RUST_IMAGE below). The
# only state kept between runs is cargo's download cache, in a named volume.
# The SDK gates run in images built from sdk/<lang>/Dockerfile, never
# published (docs/sdk.md).
#
# GNU Make 4 or newer, because make itself is the one tool that does NOT run in
# a container and so is the one place local and CI can silently disagree. macOS
# still ships 3.81, which strips a backslash-newline inside single quotes before
# the shell sees it; 4.x passes it through. Homebrew's make installs as `gmake`;
# put its gnubin directory first to get it as `make`:
#
#     export PATH="$(brew --prefix make)/libexec/gnubin:$PATH"
#
# A hard error rather than a warning, because a warning on every invocation is
# the shape a reader learns to skip. `help` — the default goal — is exempt, so a
# stock-macOS first contact still gets the target list and this remedy.
ifeq ($(firstword $(subst ., ,$(MAKE_VERSION))),3)
ifneq ($(filter-out help,$(MAKECMDGOALS)),)
$(error GNU Make $(MAKE_VERSION) — CI runs 4.x, and the two differ on recipe quoting: a gate can pass here and fail there. Use Homebrew make: export PATH="$$(brew --prefix make)/libexec/gnubin:$$PATH")
endif
endif

# `make -n` is NOT a dry run here: GNU make still executes recipe lines
# containing $(MAKE), so a "dry" run takes the gate lock and contends with a
# running gate. Refuse it outright — read the recipe, or use `make help`.
#
# `make -i` and `make -t` are refused for the same reason in the other
# direction: -i reaches the nested make and turns a failed step into exit 0,
# and -t skips the recipes, so either prints a green result for a red gate.
# The first word of MAKEFLAGS holds the single-letter flags only.
SHORT_FLAGS := $(firstword -$(MAKEFLAGS))
ifneq (,$(findstring n,$(SHORT_FLAGS)))
$(error `make -n` executes this Makefile's $$(MAKE) delegations for real (it can take the gate lock). Read the recipe instead, or run `make help`)
endif
ifneq (,$(findstring i,$(SHORT_FLAGS))$(findstring t,$(SHORT_FLAGS)))
$(error `make -i` / `make -t` turn a failed gate into exit 0. Run the gate without them)
endif
# `make -e` lets the environment override the knobs (below), which a PASS line
# would then not name.
ifneq (,$(findstring e,$(SHORT_FLAGS)))
$(error `make -e` lets the environment override the knobs. Pass them on the command line: make <target> F=<filter>)
endif

# The toolchain image: docker/toolchain.Dockerfile, published by
# .github/workflows/toolchain-image.yml and pinned here by DIGEST, which a
# rebuild cannot move the way it moves a tag.
#
#   RUST_VERSION, LLVM_COV_VERSION, CARGO_ABOUT_*, CARGO_DENY_*,
#   CARGO_MUTANTS_VERSION
#                     the pins the workflow builds with. engine:budget fails
#                     when the Dockerfile's ARG defaults say otherwise
#                     (scripts/check-toolchain-pins.sh), and the workflow fails
#                     when the image it pushed reports other tool versions
#                     (scripts/check-toolchain-image.sh)
#   TOOLCHAIN_DIGEST  that build's multi-arch index (amd64 + arm64)
#   TOOLCHAIN_HOLDS   the versions the image at TOOLCHAIN_DIGEST holds, in the
#                     form scripts/check-toolchain-image.sh prints after
#                     `holds:`. engine:verify fails when the image holds other
#                     versions. It is not compared with RUST_VERSION,
#                     LLVM_COV_VERSION, CARGO_ABOUT_VERSION, CARGO_DENY_VERSION
#                     or CARGO_MUTANTS_VERSION: during a bump, from step 1 until
#                     step 2 below, those name the new image while
#                     TOOLCHAIN_DIGEST still names the previous one. The value
#                     contains commas, so do
#                     not pass it as an argument of $(call), which splits its
#                     arguments at commas
#
# Bumping takes two pull requests, because the image is published from main:
#   1. Change the pins here and the ARG defaults in the Dockerfile, and merge.
#      The workflow pushes the new image and checks both architectures of it.
#   2. Replace the TOOLCHAIN_HOLDS and TOOLCHAIN_DIGEST lines with the two
#      lines under "Paste into the Makefile" in that run's job summary, and
#      merge.
# Until step 2 the gates still run the previous image, and engine:verify still
# passes: it compares the image with TOOLCHAIN_HOLDS, not with the pins above.
# Nothing fails when step 2 is forgotten: the pins above would then name an
# image nobody runs.
# Afterwards `make docker:clean:images` drops the previous image locally.
RUST_VERSION     := 1.100.0
LLVM_COV_VERSION := 0.9.1
# cargo-about writes the license list of the dependencies, cargo-deny checks
# their licenses. The image installs each upstream release binary, checked
# against the per-architecture checksum below.
CARGO_ABOUT_VERSION := 0.9.3
CARGO_ABOUT_SHA256_x86_64 := 3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4
CARGO_ABOUT_SHA256_aarch64 := eb4d9ff6ebd2518152a8308729431a04b3836e71d2bd5ead7aea69f91a71162e
CARGO_DENY_VERSION := 0.20.2
CARGO_DENY_SHA256_x86_64 := 9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f
CARGO_DENY_SHA256_aarch64 := 995c82be0defc7a025cae49a2aa2644ce8245c9a3318fc4103907c6a285e8c7d
# cargo-mutants runs mutation tests. Its releases have no linux aarch64
# binary, so the image builds it with `cargo install --locked`.
CARGO_MUTANTS_VERSION := 27.1.0
TOOLCHAIN_HOLDS  := rust 1.100.0, cargo-llvm-cov 0.9.1, cargo-about 0.9.3, cargo-deny 0.20.2, cargo-mutants 27.1.0
TOOLCHAIN_DIGEST := sha256:dc2e850545753ccbe8becf9e2cc50800eb3552a0b961c0ba5c6b468697db1ebf
RUST_IMAGE       := ghcr.io/kengos/xlsx-graft-toolchain@$(TOOLCHAIN_DIGEST)

# One gate at a time per working tree (scripts/gate-lock.sh explains why).
GATE_LOCK := scripts/gate-lock.sh

# Where `make quiet` parks full gate logs (gitignored). ERROR_LOG is the FIXED
# path a failure always lands at, headed with the target, the exit code and the
# last `== step ==` reached. It is removed when the same command next passes
# (RUN_NAME below), or when a bare `make verify` passes: that runs every gate,
# so it clears any failure, a `make quiet T=<anything>` run's included.
# Otherwise it is the last run that failed, not the tree's state: a narrowed
# run's PASS does not clear a failure of a wider one.
#
# A scope aggregate writes ONE log, named after the command you typed:
# `make engine:verify` writes engine_verify.log and does NOT refresh
# engine_lint.log or engine_coverage.log. Match the log to the command you ran.
LOG_DIR   := .make-logs
ERROR_LOG := $(LOG_DIR)/last-error.log

# Which TREE did that PASS/FAIL describe? A worktree session whose cwd drifts
# back into the primary checkout still finds a Makefile and prints PASS — for
# main. Every gate line names the tree so that drift is visible.
TREE_ID = $(notdir $(CURDIR))@$(shell git -C $(CURDIR) symbolic-ref --quiet --short HEAD 2>/dev/null \
	|| git -C $(CURDIR) rev-parse --short HEAD 2>/dev/null || echo '?')

# Knobs that change WHAT a gate checks (LATEST=, engine:test's P= and F=, an
# SDK's version variable such as RUBY_VER=) are set on the command line only.
# Each is defined with a bare `:=` in the file that reads it, LATEST here as
# every SDK reads it: a makefile assignment overrides the environment and
# loses to the command line, so `export F=x` does nothing, and RUN_NAME
# (MAKEOVERRIDES) names every knob a run had. `make -e` is refused above.
LATEST :=

# Parallelism cap for the heavy gates: `make engine:verify JOBS=4`.
JOBS ?=
CARGO_JOBS := $(if $(JOBS),--jobs $(JOBS))

# ONE NAME PER JOB, and verbosity is a FLAG rather than a second name. Every
# gate is a two-line PUBLIC target that hands off to `gate`; the recipe itself
# lives in a private `_<scope>-<job>` target carrying no `##`, so it never
# reaches `make help`. NAME keeps the private spelling out of the PASS line,
# the log file name and the $(ERROR_LOG) header.
#
# _IN_QUIET is set by `quiet` on the make it starts, so `make quiet T=<a public
# gate>` does not open a second `quiet` that truncates the same log file.
gate = $(if $(V)$(_IN_QUIET),$(GATE_LOCK) )$(MAKE) --no-print-directory $(if $(V)$(_IN_QUIET),$(1),quiet T=$(1) NAME=$(2))

# Run a command in the pinned toolchain image, with CARGO_HOME moved onto a
# volume that keeps cargo's download cache (registry/, git/) between runs. The
# image's own /usr/local/cargo is left unmounted: a named volume over it is
# filled from the image only while empty, so after a digest bump it would keep
# serving the previous image's cargo-llvm-cov, and a bind mount in CI would
# hide cargo itself. Its bin/ stays on PATH, which is where cargo finds the
# rustfmt and clippy proxies and cargo-llvm-cov. Moving the whole CARGO_HOME
# rather than mounting registry/ and git/ alone keeps cargo's package-cache
# lock on the volume as well, so gates of two working trees never write the
# shared cache unlocked.
#
# Nothing in the cache depends on the Rust version, so the name carries none;
# removing it costs the next gate a download, not a build. CARGO_VOLUME is
# overridable: docker takes a bare name as a named volume and an absolute path
# as a host bind mount, which would let CI restore a cache into it.
#
# Mount the REPO ROOT at /repo and let -w select engine/: paths baked in at
# compile time (CARGO_MANIFEST_DIR) then stay identical across runs, and a
# changed mount does not poison the cached test binaries in engine/target.
#
# The label names the working tree, so `make docker:clean:*` can find a
# container this tree left behind — and tell a live gate from an orphan.
#
# --init puts tini at PID 1. Without it PID 1 is `sh`, which ignores the
# SIGINT/SIGTERM docker forwards, so a Ctrl-C'd gate released its lock while
# the container kept writing engine/target under the next gate.
CARGO_VOLUME ?= xlsx-graft-cargo-cache

CARGO_IN_DOCKER = $(GATE_LOCK) docker run --rm --init \
	--label "xlsx-graft.tree=$(CURDIR)" \
	-v "$(CURDIR):/repo" -w /repo/engine \
	-e CARGO_HOME=/cargo-cache -v "$(CARGO_VOLUME):/cargo-cache" \
	$(RUST_IMAGE) sh -euc

.DEFAULT_GOAL := help

# Gates run one after another even under `make -j`: -j reaches the nested make
# that `quiet` starts, the re-entrant gate lock lets it through, and parallel
# members would interleave one log (a wrong `last step`). Cargo's own
# parallelism is JOBS=.
.NOTPARALLEL:

# One file per scope, each holding both halves of its jobs: the public
# `<scope>:<job>` wrappers and the private `_<scope>-<job>` recipes; the SDKs'
# per-language jobs are in a file per language, after mk/sdk.mk, whose
# machinery they use. What stays in THIS file is the shared machinery above and
# `help`/`quiet`/`clean`.
include mk/engine.mk
include mk/engine/licenses.mk
include mk/engine/mutants.mk
include mk/sdk.mk
include mk/sdk/ruby.mk
include mk/sdk/python.mk
include mk/sdk/dotnet.mk
include mk/sdk/jvm.mk
include mk/sdk/js.mk
include mk/sdk/php.mk
include mk/sdk/go.mk
include mk/docker.mk
include mk/excel.mk
include mk/bench.mk
include mk/bench/memory.mk
include mk/release.mk
include mk/release/dry-run.mk

.PHONY: _verify ci\:matrix help quiet verify clean clean\:all clean\:target

help: ## Show this help
	@grep -hE '^[a-zA-Z0-9_\\:-]+:.*## ' $(MAKEFILE_LIST) \
		| sed -E 's/^([a-zA-Z0-9_\\:-]+):[^#]*## /\1\t/; s/\\//g' \
		| awk -F'\t' '{printf "  \033[36m%-24s\033[0m %s\n", $$1, $$2}'

# The run's name is the command you typed: the public target (NAME, which
# defaults to T so `make quiet T=<x>` is unchanged) plus every command-line
# variable in the order given (MAKEOVERRIDES, which the nested makes inherit),
# minus the variables that change HOW a gate runs, not WHAT it checks. make
# does not decide whether a variable narrowed the gate: a PASS line that
# carries one is a run with that variable, and the bar is the bare name. A
# value must not hold a `'`.
HARNESS_VARS := T NAME V _IN_QUIET JOBS MUTANTS_JOBS CARGO_VOLUME JVM_GRADLE_SEED
RUN_ARGS = $(strip $(filter-out $(addsuffix =%,$(HARNESS_VARS)),$(MAKEOVERRIDES)))
RUN_NAME = $(strip $(or $(NAME),$(T)) $(RUN_ARGS))

quiet: ## Run ANY target this way: make quiet T=engine:test (same PASS/FAIL line; non-zero on failure)
	@if [ -z "$(T)" ]; then \
		echo "usage: make quiet T=<target>    e.g. make quiet T=engine:verify" >&2; \
		exit 2; \
	fi
	@mkdir -p $(LOG_DIR)
	@# Each run writes its own <log>.<pid> and moves it into place at the end:
	@# the redirect opens the file BEFORE the gate lock is asked, so a second
	@# gate refused by the lock would otherwise truncate the running one's log.
	@name='$(RUN_NAME)'; log="$(LOG_DIR)/$$(printf '%s' "$$name" | tr ' :/\\' '____').log"; tmp="$$log.$$$$"; \
	if $(GATE_LOCK) $(MAKE) --no-print-directory $(T) _IN_QUIET=1 > "$$tmp" 2>&1; then code=0; else code=$$?; fi; \
	mv -f "$$tmp" "$$log"; \
	if [ $$code -eq 0 ]; then \
		if [ -f "$(ERROR_LOG)" ] && { [ "$$name" = verify ] \
			|| head -1 "$(ERROR_LOG)" | grep -qxF "# FAILED: $$name"; }; then \
			rm -f "$(ERROR_LOG)"; \
		fi; \
		printf '\033[32mPASS\033[0m %s  [%s] — full log (%s lines): %s\n' \
			"$$name" '$(TREE_ID)' "$$(wc -l < "$$log" | tr -d ' ')" "$$log"; \
	else \
		step=$$(grep -E '^== ' "$$log" | tail -1); \
		{ echo "# FAILED: $$name"; \
		  echo "# tree: $(TREE_ID) ($(CURDIR))"; \
		  echo "# exit $$code at $$(date '+%Y-%m-%d %H:%M:%S')"; \
		  echo "# last step: $${step:-(none reported)}"; \
		  echo "# full log: $$log"; \
		  echo; cat "$$log"; } > "$(ERROR_LOG)"; \
		printf '\033[31mFAIL\033[0m %s  [%s] (exit %s)\n  last step : %s\n  error log : %s  <- always this path\n  full log  : %s\n' \
			"$$name" '$(TREE_ID)' "$$code" "$${step:-(none reported)}" "$(ERROR_LOG)" "$$log"; \
		printf -- '--- last 40 lines ---\n'; tail -40 "$$log"; \
		exit $$code; \
	fi

## ---- the whole bar ----------------------------------------------------
#
# One target over every scope, so CI and a contributor run the same thing.
# Each scope's `<scope>:verify` joins it as a member of `_verify`, every SDK on
# every line it supports; so do the members that are not a scope's verify:
# release:dry-run and bench:memory. LATEST=1 narrows each SDK to its latest line, for a
# faster run while iterating; CI never sets it.
#
# CI runs the same members as parallel jobs rather than one `make verify`:
# `ci:matrix` prints them, one for the engine, one for release:dry-run, one for
# bench:memory and one per SDK line, and
# .github/workflows/ci.yml's required `make verify` job passes only when all of
# them do. A scope that joins `_verify` joins CI_MATRIX too.

verify: ## The whole bar: every scope's verify, release:dry-run, bench:memory, every SDK on every supported line (LATEST=1: the latest line only)
	@$(call gate,_verify,verify)

_verify: _engine-verify _sdk-verify _release-dry-run _bench-memory

CI_MATRIX = {"include":[{"target":"engine:verify","args":""},{"target":"release:dry-run","args":""},{"target":"bench:memory","args":""}$(SDK_CI_JOBS)]}

# Not a gate: it checks nothing and prints one line of JSON, which CI reads.
ci\:matrix: ## Print verify's members as CI's job matrix (JSON, one job for the engine, one for release:dry-run, one for bench:memory and one per SDK line)
	@echo '$(CI_MATRIX)'

## ---- housekeeping ------------------------------------------------------
#
# Files inside THIS working tree only; the Docker resources are docker:clean:*.

clean: ## Remove engine/lcov.info
	rm -f engine/lcov.info

clean\:target: ## Remove this tree's engine/target (refuses while a gate runs)
	@scripts/clean-tree.sh target

clean\:all: ## Remove this tree's engine/target, engine/lcov.info, dist/, sdk/ruby/coverage/ and .make-logs/ (incl. a stale gate lock)
	@scripts/clean-tree.sh all
