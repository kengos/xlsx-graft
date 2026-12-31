#!/bin/sh
# The runs of cargo-mutants behind `make engine:mutants`, inside the toolchain
# container. mk/engine/mutants.mk says what is mutated, and the results' files.
#
#   scripts/run-mutants.sh <mutants at a time> [<cargo jobs>]
#
# 1. Each mutant against the tests of its own crate, which catch most of them
#    and take a fraction of the workspace's time to build and run.
# 2. Each mutant that run 1 did not catch (missed or timed out) against the
#    tests of the whole workspace: `--iterate` leaves out the caught and the
#    unviable ones. A mutant that only another crate's tests catch is caught.
#
# A mutant its own crate's tests catch is caught, whatever the other crates'
# tests do. Run 1 builds one crate alone, so it relies on the members taking
# their dependencies with the features of the workspace: a crate that builds
# only beside another one would have every mutant unviable.
#
# Exit codes: 0 every mutant was caught or unviable; 2 missed, 3 timeout, 4
# cargo-mutants' baseline failed; 1 a check of this script failed (an argument,
# the copy, or the tests of the workspace on the unmutated copy) or cargo-mutants
# stopped with an error of its own. The log says which.
set -eu

fail() {
  echo "engine:mutants: $1" >&2
  exit 1
}

at_a_time=$1
cargo_jobs=${2:-}
case $at_a_time in
'' | *[!0-9]* | 0*) fail "MUTANTS_JOBS=$at_a_time is not a whole number from 1" ;;
esac

# Both runs mutate one copy, so an edit of the working tree between them does
# not mix the results of two sources. cargo-mutants copies it once more, to
# /tmp/cargo-mutants-*/; in both, a test's CARGO_MANIFEST_DIR/../../fixtures is
# /tmp/fixtures.
#
# The path of the copy must stay the same: the test binaries kept in
# $output/baseline hold it (CARGO_MANIFEST_DIR), and cargo does not rebuild them
# when it changes.
repo=/repo
copy=/tmp/baseline
output=$repo/engine/target/mutants
{
  ln -s "$repo/fixtures" /tmp/fixtures &&
    mkdir "$copy" &&
    tar -C "$repo/engine" --exclude=./target -cf /tmp/baseline.tar . &&
    tar -C "$copy" -xf /tmp/baseline.tar &&
    rm /tmp/baseline.tar
} || fail "engine/ could not be copied to $copy"
cd "$copy"

# --jobserver-tasks, not cargo's --jobs, which cargo ignores under the
# jobserver cargo-mutants gives it.
mutants() {
  cargo mutants \
    --in-diff "$output/in-diff.patch" --output "$output" \
    --jobs="$at_a_time" --cargo-arg=--locked \
    ${cargo_jobs:+"--jobserver-tasks=$cargo_jobs"} "$@"
}

workspace_tests() {
  CARGO_TARGET_DIR="$output/baseline" \
    cargo test --workspace --locked ${cargo_jobs:+"--jobs=$cargo_jobs"} "$@"
}

echo "== mutants 1/2: the tests of each mutant's own crate =="
# A timeout that is too short costs one more test in run 2, not a wrong result.
code=0
mutants --test-workspace=false --timeout-multiplier=$((at_a_time + 1)) || code=$?
case $code in
2 | 3) ;;
*) exit "$code" ;;
esac

# cargo-mutants' own baseline runs only the tests of the mutated crates, so a
# failing test of another crate would fail every mutant and pass as all caught.
echo "== mutants 2/2: the tests of the workspace, on the unmutated copy =="
workspace_tests --no-run || fail "the workspace tests do not build on an unmutated copy; fix them before mutating"
start=$(date +%s)
workspace_tests || fail "the workspace tests fail on an unmutated copy; fix them before mutating"
# Twice the time the tests just took, for each mutant that shares the CPUs, and
# never below 2 minutes: a mutant that survives must end as missed, not as timed
# out.
timeout=$((($(date +%s) - start) * 2 * at_a_time))
[ "$timeout" -ge 120 ] || timeout=120

echo "== mutants 2/2: the tests of the workspace, for the mutants run 1 left (timeout ${timeout}s) =="
mutants --iterate --test-workspace=true --baseline=skip --timeout="$timeout"
