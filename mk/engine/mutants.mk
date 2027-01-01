# engine/ — mutation testing of the change since a base revision
#
# Public target `engine:mutants`, with the recipe in `_engine-mutants`, like
# mk/engine.mk. It is not a member of engine:verify (see its comment below).

.PHONY: _engine-mutants engine\:mutants

# The revision the change is measured from. A knob that changes WHAT the gate
# checks, so it is set on the command line only (`make engine:mutants
# BASE=origin/release`), with a bare `:=` like the other knobs. `origin/main`
# is the local copy: `git fetch` first, or the diff includes other people's
# changes.
BASE := origin/main

# How many mutants run at a time: `make engine:mutants MUTANTS_JOBS=1`. Like
# JOBS it changes how the gate runs, not what it checks. On 4 CPUs, 33 mutants
# took 26 minutes one at a time, 22 two and 24 three, with the same result for
# each mutant and 2.1, 2.5 and 3.3 GB of memory: the tests of one mutant already
# use every CPU.
MUTANTS_JOBS ?= 2

# cargo-mutants over the lines of engine/ that changed since BASE, the working
# tree included. Not a member of engine:verify or make verify: what it mutates
# changes with BASE and the working tree, and its time with the size of the
# diff, so it is a tool to run by hand, once the review comments on the code of a
# change are addressed and before its tests are reviewed, then on a later fix
# alone (BASE=<the commit before it>), not a bar every commit must pass.
#
# Exit codes: the FAIL line always says `exit 2`, the code make itself ends
# with when a recipe fails. The N of `make[...]: *** [...] Error N` in the log
# is the real one:
# - 0: every mutant was caught or unviable.
# - 2, 3: cargo-mutants found a mutant missed (2) or timed out (3).
# - 4: cargo-mutants's own baseline failed, the tests of the crates it mutates
#   on an unmutated copy.
# - 1: one of this recipe's own checks failed: BASE is not a commit, an
#   untracked .rs file, MUTANTS_JOBS is not a whole number from 1, or the tests
#   of the whole workspace fail or do not build on an unmutated copy (below).
#   cargo-mutants also ends with 1 on an error of its own.
# The results are in engine/target/mutants/mutants.out/: missed.txt and
# timeout.txt are the whole list. When the second run below was needed,
# caught.txt, unviable.txt and outcomes.json hold only that run's:
# previously_caught.txt has the caught and unviable ones of the first, and
# mutants.out.old/ its outcomes.json and logs.
#
# - The diff is taken by the git of the host, not the container's: the .git of
#   a worktree is a file that points outside the mounted directory.
# - The git options pin the diff to the format cargo-mutants reads, whatever
#   the git config of the host says: `--no-ext-diff` (a `diff.external` tool
#   writes another format), `--no-color`, `--src-prefix=a/ --dst-prefix=b/`
#   (`diff.mnemonicPrefix` makes the prefixes c/ and w/, which match no path),
#   `--no-renames` (a moved file is a deletion and an addition, so the whole
#   file at its new path is mutated, not an entry with no hunk). Tried with a
#   `git mv` of a .rs file: cargo-mutants 27.1.0 takes the deletion entry
#   (`+++ /dev/null`) without an error and mutates nothing for it.
# - The pathspec holds only .rs files, the only files cargo-mutants mutates; a
#   change to Cargo.lock or a .md is not passed to it, and a change with no
#   .rs file starts no Docker.
# - `--merge-base` compares the working tree with the common ancestor of BASE
#   and HEAD, so changes not yet committed are in the diff. An untracked .rs
#   file is not in it, so it fails the gate until `git add -N <file>`: passing
#   without mutating a new file would be a wrong PASS.
# - `--relative=engine` drops the `engine/` prefix, because cargo-mutants
#   matches the paths of the diff against paths relative to the workspace
#   (engine/).
# - cargo-mutants mutates copies in /tmp of the container. `--in-place` would
#   avoid them but rewrites the mounted sources, and an interrupted run leaves
#   the rewrite in them. A test's CARGO_MANIFEST_DIR/../../fixtures resolves to
#   /tmp/fixtures there, a symlink to the mounted fixtures/; this holds while
#   TMPDIR is unset. A test that reads another path outside engine/ (../../sdk,
#   ...) fails.
# - scripts/run-mutants.sh runs cargo-mutants once or twice. The coverage bar
#   is 100% of the whole workspace, so a line that only another crate's tests
#   check must not be reported as missed. But the tests of the whole workspace
#   take about 25 seconds to build and 80 to run for each mutant, and its own
#   crate's tests catch most. So the first run tests each mutant with its own
#   crate's tests, and the second only the mutants the first did not catch with
#   the whole workspace's, which must first pass on an unmutated copy. Their
#   build of that copy is kept in engine/target/mutants/baseline.
# - JOBS caps cargo's parallelism in the builds: the mutants that run at a time
#   share JOBS jobs, and each has one more of its own. MUTANTS_JOBS (above) is
#   how many mutants run at a time.
engine\:mutants: ## cargo-mutants over the engine/ .rs change since BASE (default origin/main), working tree included; not in engine:verify
	@$(call gate,_engine-mutants,engine:mutants)

_engine-mutants:
	@echo "== mutants (diff since $(BASE)) =="
	@git rev-parse --verify --quiet '$(BASE)^{commit}' >/dev/null || { \
		echo "BASE=$(BASE) is not a commit here (git fetch first?)"; exit 1; }
	@untracked=$$(git ls-files --others --exclude-standard -- ':(glob)engine/**/*.rs'); \
	if [ -n "$$untracked" ]; then \
		echo "$$untracked" | while read -r f; do \
			echo "$$f: untracked; \`git add -N $$f\` so the diff includes it"; done; \
		exit 1; fi
	@mkdir -p engine/target/mutants
	@git diff --no-ext-diff --no-color --no-renames --src-prefix=a/ --dst-prefix=b/ \
		--merge-base '$(BASE)' --relative=engine -- ':(glob)engine/**/*.rs' \
		> engine/target/mutants/in-diff.patch
	@if [ ! -s engine/target/mutants/in-diff.patch ]; then \
		echo "no .rs change under engine/ since $(BASE); nothing to mutate"; exit 0; fi; \
	$(CARGO_IN_DOCKER) '/repo/scripts/run-mutants.sh "$(MUTANTS_JOBS)" "$(JOBS)"' \
	|| { code=$$?; echo; if [ $$code = 2 ]; then \
		echo "-- surviving mutants: engine/target/mutants/mutants.out/missed.txt --"; \
		else echo "-- results: engine/target/mutants/mutants.out/ --"; fi; exit $$code; }; \
	echo "-- surviving mutants: engine/target/mutants/mutants.out/missed.txt --"
