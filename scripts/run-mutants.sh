#!/bin/sh
# The run of cargo-mutants behind `make engine:mutants`, inside the toolchain
# container; mk/engine/mutants.mk says what is mutated and why.
#
#   scripts/run-mutants.sh [<cargo jobs>]
set -eu

jobs=${1:-}

ln -s /repo/fixtures /tmp/fixtures
mkdir /tmp/baseline
tar -C /repo/engine --exclude=./target -cf - . | tar -C /tmp/baseline -xf -
(cd /tmp/baseline && CARGO_TARGET_DIR=/repo/engine/target/mutants/baseline \
  cargo test --workspace --locked ${jobs:+--jobs "$jobs"}) \
  || { echo "engine:mutants: the workspace tests fail on an unmutated copy at /tmp/baseline; fix them before mutating" >&2; exit 1; }
cd /repo/engine && cargo mutants \
  --in-diff target/mutants/in-diff.patch --output target/mutants \
  --test-workspace=true --minimum-test-timeout=120 \
  --cargo-arg=--locked ${jobs:+"--cargo-arg=--jobs=$jobs"}
