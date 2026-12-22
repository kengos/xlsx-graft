# bench — comparing xlsx-graft with the Ruby xlsx gems (bench/ruby) and the
# Python xlsx libraries (bench/python)
#
# Not a gate: the result changes with the machine and the day, not with the
# commit. None of these targets (bench:try included) prints PASS/FAIL as a
# gate does, none is a member of `verify` or of `ci:matrix`, and each prints the
# raw output of what it ran. The one gate that uses this image and compare.rb is
# bench:memory (mk/bench/memory.mk), which checks peak memory (never time) and
# is a member of `verify`.
#
# The scripts run in an image built from bench/ruby/Dockerfile (the build
# context is bench/, which holds bench/ruby and bench/python), never published,
# on the latest Ruby line the SDK gates (RUBY_LINES); the Python libraries are
# in a virtual environment of it, BENCH_PYTHON. The container
# gets 8 GiB of memory and no swap, so a reader that needs more is killed and
# reported as such. The tag carries a hash of the files the image is built from
# (as in mk/sdk.mk), because the benchmarks of two working trees may run at once.
#
# Every target holds the gate lock (GATE_LOCK) while it runs, which can be hours
# on bench:compare: a `make engine:verify` of the same working tree waits for it.
# The lock is needed because _engine-capi-lib deletes dist/capi/local.
#
# Both bench targets run fixtures:generate first, which writes the books again,
# so that the books measured are the ones the checked-out fixtures-gen writes.
#
# BENCH_COMMIT and BENCH_HOST are passed in as environment variables and
# printed in the report's conditions: the commit (with `-dirty` when the tree
# has changes) and the machine (scripts/bench-host.sh).

.PHONY: _bench-image bench\:cli bench\:compare bench\:lock bench\:try

BENCH_RUBY_PATCH := $(RUBY_PATCH_$(lastword $(RUBY_LINES)))
BENCH_IMAGE_INPUTS := $(addprefix bench/ruby/,Dockerfile Gemfile Gemfile.lock) bench/python/requirements.txt
BENCH_IMAGE_HASH := $(shell cat $(BENCH_IMAGE_INPUTS) 2>/dev/null | git hash-object --stdin | cut -c1-12)
BENCH_IMAGE := xlsx-graft-bench-ruby:$(BENCH_RUBY_PATCH)-$(BENCH_IMAGE_HASH)

# The same container label and --init as CARGO_IN_DOCKER; --pull never because
# the image exists only locally. The repository is mounted at /repo, which is
# also the working directory, so the scripts' paths are relative to it.
BENCH_IN_DOCKER = $(GATE_LOCK) docker run --rm --init --pull never \
	--memory 8g --memory-swap 8g \
	--label "xlsx-graft.tree=$(CURDIR)" \
	-v "$(CURDIR):/repo" -w /repo \
	-e XLSX_GRAFT_LIBRARY=/repo/$(CAPI_LOCAL)/libxlsx_graft_capi.so \
	-e XLSX_GRAFT_CLI=/repo/$(CLI_LOCAL)/xlsx-graft \
	-e XLSX_GRAFT_FIXTURES_GEN=/repo/$(FIXTURES_GEN_LOCAL)/xlsx-graft-fixtures-gen \
	-e "BENCH_COMMIT=$$(git rev-parse --short HEAD)$$(test -z "$$(git status --porcelain)" || echo -dirty)" \
	-e "BENCH_HOST=$$(scripts/bench-host.sh)" \
	$(BENCH_IMAGE)

# The Python of the image: Debian bookworm's python3, whose line the
# requirements are resolved for, and the pip-tools that resolves them.
BENCH_PYTHON_LINE := 3.11
BENCH_PIP_TOOLS := 7.5.3
# pip-tools 7.5.3 with click 8.3 or newer writes `--no-index` and `=None`
# options that were not given into requirements.txt's header; 8.2.1 does not.
BENCH_CLICK := 8.2.1

# Writes bench/ruby/Gemfile.lock and bench/python/requirements.txt and does NOT
# go through `quiet`, like sdk:lock:ruby, and for the same reason runs on the
# plain ruby and python images: the bench image installs from the lockfiles, so
# it cannot be the one that makes them.
# --add-platform adds two platforms, CI's and an Apple Silicon Mac's Docker;
# the others in the lockfile are added by Bundler, to match nokogiri's
# precompiled gems. requirements.txt is made by pip-compile from
# requirements.in, with the hash of every file of every package (the image
# installs with --require-hashes), on the Python line of Debian bookworm.
bench\:lock: ## Re-resolve bench/ruby/Gemfile.lock and bench/python/requirements.txt after a Gemfile or requirements.in edit (then: git add them)
	@echo "== bench:lock (Ruby $(BENCH_RUBY_PATCH), Python $(BENCH_PYTHON_LINE)) =="
	$(GATE_LOCK) docker run --rm --init --label "xlsx-graft.tree=$(CURDIR)" \
		-v "$(CURDIR):/repo" -w /repo/bench/ruby ruby:$(BENCH_RUBY_PATCH)-slim-bookworm \
		bundle lock --add-platform x86_64-linux aarch64-linux
	$(GATE_LOCK) docker run --rm --init --label "xlsx-graft.tree=$(CURDIR)" \
		-v "$(CURDIR):/repo" -w /repo/bench/python python:$(BENCH_PYTHON_LINE)-slim-bookworm \
		sh -euc 'pip install --quiet --no-cache-dir --root-user-action=ignore pip-tools==$(BENCH_PIP_TOOLS) click==$(BENCH_CLICK) \
			&& pip-compile --quiet --generate-hashes --allow-unsafe --strip-extras -o requirements.txt requirements.in'

_bench-image:
	@echo "== bench image (Ruby $(BENCH_RUBY_PATCH), Python $(BENCH_PYTHON_LINE)) =="
	@docker build -q --label "xlsx-graft.tree=$(CURDIR)" --build-arg RUBY_VERSION=$(BENCH_RUBY_PATCH) \
		-f bench/ruby/Dockerfile -t $(BENCH_IMAGE) bench >/dev/null

# BENCH_READERS narrows what bench:compare and bench:cli measure to the readers
# it names (a comma-separated list of the names in bench/ruby/plan.rb, such as
# BENCH_READERS=cli_write,cli_edit); when BENCH_READERS is empty, bench:compare
# and bench:cli measure every reader they run.
BENCH_READERS ?=
BENCH_READERS_ARG = $(if $(BENCH_READERS),--readers $(BENCH_READERS))

# Every book of Plan::BOOKS (the four `make fixtures:generate` writes) with
# every Ruby reader, every Ruby and Python writer and editor, and the CLI, three runs each: peak memory and time, with the cost of loading the reader
# subtracted. Takes hours when a reader needs the 30 minutes it is allowed on a
# book of 1,000,000 rows.
bench\:compare: fixtures\:generate _engine-capi-lib _engine-cli-bin _engine-fixtures-gen-bin _bench-image ## Compare xlsx-graft with the Ruby and Python xlsx libraries (read, write and edit) on the generated workbooks; BENCH_READERS narrows it; writes dist/bench/compare.json and .md (not in verify)
	@echo "== bench:compare =="
	$(BENCH_IN_DOCKER) bundle exec ruby bench/ruby/compare.rb $(BENCH_READERS_ARG) --out dist/bench/compare

# The engine's programs alone (the CLI's read, verify, write and edit, and the
# fixtures-gen binary that writes),
# for a machine with no Ruby comparison to make (CI's runner).
bench\:cli: fixtures\:generate _engine-cli-bin _engine-fixtures-gen-bin _bench-image ## Measure the CLI's read, verify, write and edit and the engine's write on the generated workbooks; BENCH_READERS narrows it; writes dist/bench/cli.json and .md (not in verify)
	@echo "== bench:cli =="
	$(BENCH_IN_DOCKER) bundle exec ruby bench/ruby/compare.rb --only cli $(BENCH_READERS_ARG) --out dist/bench/cli

# Every writer and editor of the benchmarks (the Ruby gems, openpyxl and the CLI)
# once on a workbook of BENCH_TRY_ROWS rows, and what each wrote read back with
# the CLI (bench/ruby/try.rb): a line PASS or FAIL for each, one for the loading
# of each library alone (its script with --require-only), and one for whether
# openpyxl has lxml. Not a gate and not a member of verify, for it prints a line
# per run, not one PASS/FAIL line.
BENCH_TRY_ROWS ?= 10

bench\:try: _engine-cli-bin _engine-fixtures-gen-bin _bench-image ## Run each writer and editor of the benchmarks on BENCH_TRY_ROWS (10) rows and check what it wrote (not a gate, not in verify)
	@echo "== bench:try ($(BENCH_TRY_ROWS) rows) =="
	$(BENCH_IN_DOCKER) bundle exec ruby bench/ruby/try.rb $(BENCH_TRY_ROWS) fixtures/generated/try
