# engine/ — the Rust workspace: gates and lockfile
#
# Every target defined here is named `engine:<job>` (public) or `_engine-<job>`
# (private, carrying the recipe).

.PHONY: _engine-budget _engine-capi-abi _engine-capi-lib _engine-cli-bin _engine-clippy _engine-coverage \
        _engine-doctest _engine-fixtures-gen-bin _engine-fmt _engine-lint _engine-mcp-bin _engine-napi _engine-test _engine-toolchain \
        _engine-verify \
        engine\:budget engine\:capi-abi engine\:capi-lib engine\:cli-bin engine\:clippy \
        engine\:coverage engine\:coverage-why engine\:fmt engine\:format engine\:lint \
        engine\:lock engine\:mcp-bin engine\:napi engine\:test engine\:update engine\:verify

## ---- lockfile ----------------------------------------------------------
#
# These WRITE engine/Cargo.lock and deliberately do NOT go through `quiet`:
# you want to read what moved. They prove nothing — run engine:verify after.
#
#   engine:lock    re-resolve after a MANIFEST edit. A dependency that already
#                  satisfies its range does not move. `cargo metadata` resolves
#                  without compiling, so this is seconds rather than a build.
#   engine:update  bump to the newest release each range still allows. It
#                  moves things you did not name, so read the lockfile diff.
#
# After either, run `make engine:licenses-write` (mk/engine/licenses.mk):
# engine:licenses fails when THIRD-PARTY-LICENSES does not match the lockfile.

engine\:lock: ## Re-resolve engine/Cargo.lock after a Cargo.toml edit (then: git add engine/Cargo.lock)
	@echo "== engine:lock =="
	$(CARGO_IN_DOCKER) 'cargo metadata --format-version 1 >/dev/null'

engine\:update: ## Bump engine/ deps within their Cargo.toml ranges (then: git add engine/Cargo.lock)
	@echo "== engine:update =="
	$(CARGO_IN_DOCKER) 'cargo update'

## ---- engine -----------------------------------------------------------

# The scope's WHOLE bar; engine:budget / engine:fmt / engine:clippy /
# engine:test are the fast slices to iterate on. Coverage runs the unit and
# integration tests; llvm-cov measures doctests only on nightly, so they run as
# their own member (kept out of coverage, where a failing doctest would leave
# coverage-why saying "every line is covered"). capi-abi is the one check on
# the shared library itself, which no test links; it runs before coverage
# because it is the cheaper of the two. budget needs no Docker, so it fails
# before the first pull; toolchain comes next, since every member after it is
# only worth as much as the image it ran in. budget runs once, not again
# inside lint: make builds a prerequisite once per run.
engine\:verify: ## Verify engine/ — budget + toolchain pins + fixtures/ (README rows, only workbooks, the README and AppleScripts and no links, allowed parts, account fields and HyperlinkBase empty or absent, no absPath, alternateUrls, refreshedBy, fileSharing, securityDescriptor or home folder paths, external targets file names, Office Script list placeholder, VBA project only macro.xlsm's reviewed one, the one part allowed a home folder path) + cargo deny (licenses, bans, sources) + THIRD-PARTY-LICENSES matches cargo-about, NOTICE files of the dependencies included + fmt + clippy + tests at 100% line coverage + doctests + C ABI symbols
	@$(call gate,_engine-verify,engine:verify)

_engine-verify: _engine-budget _engine-toolchain _engine-deny _engine-licenses _engine-lint \
                _engine-capi-abi _engine-coverage _engine-doctest

# The pinned digest holds the versions TOOLCHAIN_HOLDS names. A digest copied
# from the wrong run, or a TOOLCHAIN_HOLDS not updated when TOOLCHAIN_DIGEST
# changed, fails here rather than passing every gate on a toolchain the
# Makefile does not name. This recipe calls the script without CARGO_IN_DOCKER,
# because the script runs `docker run` itself (it writes no file, so the
# container needs no repository mount).
_engine-toolchain:
	@echo "== toolchain image =="
	@scripts/check-toolchain-image.sh --holds '$(TOOLCHAIN_HOLDS)' $(RUST_IMAGE)

_engine-doctest:
	@echo "== doctest =="
	$(CARGO_IN_DOCKER) 'cargo test --workspace --doc --locked $(CARGO_JOBS)'

engine\:lint: ## engine/ line budget + //! headers + crate lint opt-in + fmt --check + clippy -D warnings
	@$(call gate,_engine-lint,engine:lint)

_engine-lint: _engine-budget _engine-fmt _engine-clippy

engine\:budget: ## .rs line budget + //! headers + every crate opts into the workspace lints + toolchain pins + fixtures/ (README rows, only workbooks, the README and AppleScripts and no links, allowed parts, account fields and HyperlinkBase empty or absent, no absPath, alternateUrls, refreshedBy, fileSharing, securityDescriptor or home folder paths, external targets file names, Office Script list placeholder, VBA project only macro.xlsm's reviewed one, the one part allowed a home folder path) (no Docker)
	@$(call gate,_engine-budget,engine:budget)

_engine-budget:
	@echo "== line budget =="
	@scripts/check-line-budget.sh
	@echo "== crate lints =="
	@scripts/check-crate-lints.sh
	@echo "== toolchain pins =="
	@scripts/check-toolchain-pins.sh
	@echo "== fixtures =="
	@scripts/check-fixtures.sh

engine\:fmt: ## cargo fmt --check
	@$(call gate,_engine-fmt,engine:fmt)

_engine-fmt:
	@echo "== fmt =="
	$(CARGO_IN_DOCKER) 'cargo fmt --all -- --check'

engine\:format: ## cargo fmt (apply formatting)
	$(CARGO_IN_DOCKER) 'cargo fmt --all'

engine\:clippy: ## cargo clippy -D warnings (JOBS=N caps parallelism)
	@$(call gate,_engine-clippy,engine:clippy)

_engine-clippy:
	@echo "== clippy =="
	$(CARGO_IN_DOCKER) 'cargo clippy --workspace --all-targets --all-features --locked $(CARGO_JOBS) -- -D warnings'

# P=<crate> and F=<name filter> narrow the run for the edit-run-edit loop
# (`make engine:test P=xlsx-graft-core`, `… F=version`, or both). A narrowed
# run SKIPS the C ABI symbol check below and proves nothing about what it
# skipped: finish with engine:verify. Command line only (Makefile § knobs).
P :=
F :=

engine\:test: ## cargo test --workspace --locked + the C ABI symbol check (P=<crate> F=<filter> narrow it)
	@$(call gate,_engine-test,engine:test)

_engine-test:
	@echo "== test$(if $(P), P=$(P))$(if $(F), F=$(F)) =="
	$(CARGO_IN_DOCKER) 'cargo test $(if $(P),$(foreach p,$(P),-p $(p)),--workspace) --locked $(CARGO_JOBS) $(F)'
	@$(if $(or $(P),$(F)),echo "== capi abi SKIPPED (narrowed run) ==",:)
ifeq ($(strip $(P)$(F)),)
	@$(MAKE) --no-print-directory _engine-capi-abi
endif

## ---- capi (the C ABI shared library the FFI SDKs load) -----------------

# `cargo test` links only the rlib, so a Rust test stays green when an export
# loses `#[unsafe(no_mangle)]` or the hand-written header names a function the
# library does not export. This builds the cdylib and compares its dynamic
# symbol table with include/xlsx_graft.h (scripts/check-capi-symbols.sh). nm
# comes with the toolchain image, so both steps run in the same container.
CAPI_SO     := target/debug/libxlsx_graft_capi.so
CAPI_HEADER := capi/include/xlsx_graft.h

engine\:capi-abi: ## Build the C ABI library and check its exports match include/xlsx_graft.h
	@$(call gate,_engine-capi-abi,engine:capi-abi)

_engine-capi-abi:
	@echo "== capi abi =="
	$(CARGO_IN_DOCKER) 'cargo build -p xlsx-graft-capi --locked $(CARGO_JOBS) \
		&& ../scripts/check-capi-symbols.sh $(CAPI_SO) $(CAPI_HEADER)'

# The SDKs load a RELEASE build of the same library, for the architecture of
# the Docker host (arm64 Linux on an Apple Silicon Mac), from the gitignored
# CAPI_LOCAL. The directory is emptied first so a library left by an earlier
# run never stands in for this one, and it must end up holding exactly one
# library: an SDK picks it up without naming its extension. The symbol check
# then runs on the copy the SDKs will load, not on the debug build above.
CAPI_LOCAL := dist/capi/local

engine\:capi-lib: ## Build the release C ABI library for the Docker host's arch into dist/capi/local (the SDKs load it)
	@$(call gate,_engine-capi-lib,engine:capi-lib)

_engine-capi-lib:
	@echo "== capi lib (release, Docker host arch) =="
	$(CARGO_IN_DOCKER) 'out=/repo/$(CAPI_LOCAL); rm -rf "$$out"; mkdir -p "$$out"; \
		cargo build -p xlsx-graft-capi --release --locked $(CARGO_JOBS); \
		for lib in target/release/libxlsx_graft_capi.so target/release/libxlsx_graft_capi.dylib \
		           target/release/xlsx_graft_capi.dll; do \
			if [ -f "$$lib" ]; then cp "$$lib" "$$out/"; fi; \
		done; \
		count=$$(ls "$$out" | wc -l); \
		[ "$$count" -eq 1 ] || { echo "capi-lib: expected one library in $(CAPI_LOCAL)/, found $$count" >&2; ls "$$out" >&2; exit 1; }; \
		lib=$$(ls "$$out"); \
		../scripts/check-capi-symbols.sh "$$out/$$lib" $(CAPI_HEADER); \
		echo "engine library: $(CAPI_LOCAL)/$$lib"'

## ---- napi (the Node.js addon the JS SDK loads) -------------------------

# Node.js cannot load the C ABI library (no FFI on the lines the JS SDK
# supports), so the JS SDK loads an addon that links it statically. This
# builds the addon in release, with its N-API shim (the `shim` feature, which
# no test or coverage run builds), for the Docker host's arch, and renames the
# cdylib to the `.node` Node.js `require()`s. As in engine:capi-lib, the
# directory is emptied first so an addon left by an earlier run never stands
# in for this one. The build runs in the Linux toolchain container, so the
# cdylib is always a `.so`. Not part of engine:verify: whether the addon loads
# and answers is what the JS SDK's gate checks, through Node.js itself.
NAPI_LOCAL := dist/napi/local

engine\:napi: ## Build the release Node.js addon for the Docker host's arch into dist/napi/local (the JS SDK loads it)
	@$(call gate,_engine-napi,engine:napi)

_engine-napi:
	@echo "== napi addon (release, Docker host arch) =="
	$(CARGO_IN_DOCKER) 'out=/repo/$(NAPI_LOCAL); rm -rf "$$out"; mkdir -p "$$out"; \
		cargo build -p xlsx-graft-napi --release --features shim --locked $(CARGO_JOBS); \
		cp target/release/libxlsx_graft_napi.so "$$out/xlsx_graft.node"; \
		echo "node addon: $(NAPI_LOCAL)/xlsx_graft.node"'

## ---- cli (the CLI the PHP and Go SDKs run) ------------------------------

# The PHP and Go SDKs do not load the engine: they run the CLI as a
# subprocess. This builds it in release for the Docker host's arch into the
# gitignored CLI_LOCAL. As in engine:capi-lib, the directory is emptied first
# so a binary left by an earlier run never stands in for this one. The build
# runs in the Linux toolchain container, so the binary has no extension. The
# copy is then run once in the same container, and the version it prints under
# `--format json` must be the workspace version in engine/Cargo.toml: a binary
# that does not start, or whose `version` key is missing or not that version,
# fails here. Other keys the JSON may gain later do not matter. Not part of
# engine:verify: whether the SDKs can run it and read its answer is what the
# PHP and Go SDKs' gates check.
CLI_LOCAL := dist/cli/local

engine\:cli-bin: ## Build the release CLI for the Docker host's arch into dist/cli/local (the PHP and Go SDKs run it)
	@$(call gate,_engine-cli-bin,engine:cli-bin)

_engine-cli-bin:
	@echo "== cli binary (release, Docker host arch) =="
	$(CARGO_IN_DOCKER) 'out=/repo/$(CLI_LOCAL); rm -rf "$$out"; mkdir -p "$$out"; \
		cargo build -p xlsx-graft-cli --bin xlsx-graft --release --locked $(CARGO_JOBS); \
		cp target/release/xlsx-graft "$$out/"; \
		want=$$(sed -n "/^\[workspace.package\]/,/^\[/s/^version = \"\(.*\)\"$$/\1/p" Cargo.toml); \
		[ -n "$$want" ] || { echo "cli-bin: no [workspace.package] version in engine/Cargo.toml" >&2; exit 1; }; \
		json=$$("$$out/xlsx-graft" --version --format json); \
		have=$$(printf "%s\n" "$$json" | sed -n "s/.*\"version\":\"\([^\"]*\)\".*/\1/p"); \
		[ "$$have" = "$$want" ] \
			|| { echo "cli-bin: --version --format json printed $$json, but engine/Cargo.toml says $$want" >&2; exit 1; }; \
		echo "cli binary: $(CLI_LOCAL)/xlsx-graft"'

## ---- mcp (the MCP server, to register with an MCP client by hand) ------

# Builds xlsx-graft-mcp (the crate of the same name) in release for the Docker
# host's arch into the gitignored MCP_LOCAL. As in engine:capi-lib, the
# directory is emptied first so a binary left by an earlier run never stands
# in for this one. The build runs in the Linux toolchain container, so the
# binary is a Linux executable with no extension. The binary in MCP_LOCAL is
# then run once in the same container with one `initialize` request
# (protocol revision 2025-06-18) as the only line of its standard input. The
# server exits with code 0 when its standard input reaches end of file, so
# the pipeline ends after the server writes the answer to the one request.
# The `serverInfo` of the answer must hold `name` xlsx-graft-mcp and
# `version` the workspace version in engine/Cargo.toml. Other keys of
# `serverInfo` do not matter. engine:mcp-bin fails when the binary exits with
# a non-zero code, writes no response line that holds `serverInfo`, or
# answers another name or version. Not part of engine:verify, which builds
# and tests the same crate in debug; neither CI nor `make verify` runs
# engine:mcp-bin. A person runs engine:mcp-bin to build the binary that they
# register with an MCP client by hand. On a host that is not Linux, such as
# macOS, the MCP client cannot run the binary itself: the command the person
# registers runs the binary in a container of the toolchain image (RUST_IMAGE)
# with `docker run -i --rm`, with MCP_LOCAL and the folder of the workbooks
# mounted, and the tools are given the workbooks' paths in the container.
MCP_LOCAL := dist/mcp/local

engine\:mcp-bin: ## Build the release MCP server for the Docker host's arch into dist/mcp/local (to register with an MCP client by hand)
	@$(call gate,_engine-mcp-bin,engine:mcp-bin)

_engine-mcp-bin:
	@echo "== mcp binary (release, Docker host arch) =="
	$(CARGO_IN_DOCKER) 'out=/repo/$(MCP_LOCAL); rm -rf "$$out"; mkdir -p "$$out"; \
		cargo build -p xlsx-graft-mcp --bin xlsx-graft-mcp --release --locked $(CARGO_JOBS); \
		cp target/release/xlsx-graft-mcp "$$out/"; \
		want=$$(sed -n "/^\[workspace.package\]/,/^\[/s/^version = \"\(.*\)\"$$/\1/p" Cargo.toml); \
		[ -n "$$want" ] || { echo "mcp-bin: no [workspace.package] version in engine/Cargo.toml" >&2; exit 1; }; \
		json=$$(printf "%s\n" "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"mcp-bin\",\"version\":\"0\"}}}" \
			| "$$out/xlsx-graft-mcp"); \
		info=$$(printf "%s\n" "$$json" | sed -n "s/.*\"serverInfo\":\({[^}]*}\).*/\1/p"); \
		name=$$(printf "%s\n" "$$info" | sed -n "s/.*\"name\":\"\([^\"]*\)\".*/\1/p"); \
		have=$$(printf "%s\n" "$$info" | sed -n "s/.*\"version\":\"\([^\"]*\)\".*/\1/p"); \
		[ "$$name" = "xlsx-graft-mcp" ] && [ "$$have" = "$$want" ] \
			|| { echo "mcp-bin: initialize answered $${info:-$${json:-no response line}}, but the name must be xlsx-graft-mcp and engine/Cargo.toml says $$want" >&2; exit 1; }; \
		echo "mcp binary: $(MCP_LOCAL)/xlsx-graft-mcp"'

# The fixtures-gen binary in release mode, for compare.rb to write the NDJSON
# the CLI's `write` reads (`shared-ops`, `ops-worst`) and, with `ops-worst`,
# the policy that session runs under. Private, as it is not a gate: it prints
# no PASS/FAIL line. The binary is built before the run begins, so that the
# build is not part of what is measured. The NDJSON of one workbook of one row
# is written by `shared-ops`, as a check that the binary runs.
FIXTURES_GEN_LOCAL := dist/fixtures-gen/local

_engine-fixtures-gen-bin:
	@echo "== fixtures-gen binary (release, Docker host arch) =="
	$(CARGO_IN_DOCKER) 'out=/repo/$(FIXTURES_GEN_LOCAL); rm -rf "$$out"; mkdir -p "$$out"; \
		cargo build -p xlsx-graft-fixtures-gen --bin xlsx-graft-fixtures-gen --release --locked $(CARGO_JOBS); \
		cp target/release/xlsx-graft-fixtures-gen "$$out/"; \
		tmp=$$(mktemp -d); \
		"$$out/xlsx-graft-fixtures-gen" shared-ops "$$tmp" shared-1 >/dev/null \
			|| { echo "fixtures-gen-bin: shared-ops shared-1 failed" >&2; exit 1; }; \
		[ -s "$$tmp/shared-1.ndjson" ] \
			|| { echo "fixtures-gen-bin: shared-ops wrote no shared-1.ndjson" >&2; exit 1; }; \
		rm -rf "$$tmp"; \
		echo "fixtures-gen binary: $(FIXTURES_GEN_LOCAL)/xlsx-graft-fixtures-gen"'

## ---- coverage ----------------------------------------------------------

# Measured over the WHOLE workspace, not per crate. The `rm -f lcov.info` is
# load-bearing: when a test does not compile or fails, llvm-cov writes no report, and
# coverage-why.sh would otherwise reprint the PREVIOUS run's uncovered lines.
engine\:coverage: ## cargo llvm-cov, blocking at 100% lines (names the offending lines on failure)
	@$(call gate,_engine-coverage,engine:coverage)

_engine-coverage:
	@echo "== coverage (100% lines) =="
	@$(CARGO_IN_DOCKER) 'rm -f lcov.info; \
		cargo llvm-cov --workspace --locked --fail-under-lines 100 $(CARGO_JOBS) \
			--lcov --output-path lcov.info' \
	|| { code=$$?; \
	     echo; echo "-- which lines? (scripts/coverage-why.sh) --"; \
	     $(MAKE) --no-print-directory engine:coverage-why || true; \
	     exit $$code; }

engine\:coverage-why: ## Name the lines that failed the coverage gate (reads engine/lcov.info; no re-run)
	@scripts/coverage-why.sh
