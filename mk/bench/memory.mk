# bench:memory — the gate on the peak memory of the CLI's read and verify, of the engine's write, with and without its self-verification, and of a write session of the worst ops
#
# Unlike the rest of bench (mk/bench.mk), a gate and a member of `verify` and
# of `ci:matrix`: it prints one PASS/FAIL line, exits non-zero on FAIL and keeps
# its log in .make-logs/. It checks peak memory, never time, which changes with
# the machine and the day; a run that fails or reads the wrong number of rows
# fails it too.
#
# It runs the CLI's `read` and `verify` on fixtures/generated/shared-100000.xlsx
# and shared-1000000.xlsx (written by fixtures:generate), and the engine's
# writer (`xlsx-graft-fixtures-gen write-shared`, which writes the same rows
# as `shared-<n>` with a RowsWriter, into fixtures/generated/written/, and
# `write-shared-verified`, which also verifies the file it wrote, with the
# default policy and rules and an empty baseline, before it replaces the file
# at the path), through bench/ruby/compare.rb: three runs each, the largest
# peak RSS of the runs by GNU `/usr/bin/time -v`, in the same container as
# bench:cli (30 minutes, 8 GiB). bench/ruby/memory.rb then checks the result
# against two promises for each reader (cli_read, cli_verify, engine_write and
# engine_write_verified):
#
# 1. The peak on 1,000,000 rows is at most BENCH_MEMORY_PEAK_MIB (for the
#    reads) or BENCH_MEMORY_WRITE_PEAK_MIB (for the two writes).
# 2. The peak on 1,000,000 rows is at most the peak on 100,000 rows plus
#    BENCH_MEMORY_GROWTH_MIB, the default sharedStringsSpillBytes: the shared
#    strings table may grow up to that before it moves to a temporary file.
#    engine_write and engine_write_verified use the same
#    BENCH_MEMORY_GROWTH_MIB: the RowsWriter holds
#    the deflated rows in memory up to part_spill_bytes (8 MiB), and
#    PackageEdit::finish holds the deflated worksheet part, which its
#    DeflateWriter writes, up to the same size, before each moves its bytes to
#    a temporary file, so the growth is expected to stay within 16 MiB.
#    engine_write_verified reads the file back to verify it once it is
#    written, so its peak is about the larger of the write's and the verify's
#    (the CLI's verify does not grow with the rows), plus the findings it holds
#    (none for a workbook that passes), and not their sum; the peaks of the write and of the write with the
#    check are measured in docs/benchmarks.md.
#
# BENCH_MEMORY_WRITE_PEAK_MIB is chosen for the writes the way the other limits
# are, from the measurements in docs/benchmarks.md.
#
# The third promise is about reading the lines of a write session, which the
# rows do not test: compare.rb has `xlsx-graft-fixtures-gen ops-worst` write a
# session of NDJSON (create, 8 sheets and, in each, lines of nearly 1 MiB, the
# most a line may take, whose parsing into a tree of JSON values would take
# the most memory: lines of rows with no cell, rows of 16,384 cells, rows of
# 16,384 strings written as escapes, and cells of strings of 32,767 characters
# written as \uXXXX escapes; a `style` op and a `setDefinedName` op of about
# the same size; save), and runs it with `xlsx-graft-fixtures-gen write-ops` (the host's
# `write_path` under a policy that is the default but for maxFormulaBytes,
# raised to 1 MiB, and the default limits) as the reader engine_ops
# on the book ops-worst, three runs. memory.rb checks that its peak is at most
# BENCH_MEMORY_OPS_PEAK_MIB. Measured: the peak of the whole process is 17
# MiB (the session verifies the workbook it writes). A tree of JSON values
# (dozens of times the line) would take more than BENCH_MEMORY_OPS_PEAK_MIB.
#
# The limits are described in docs/benchmarks.md. Changing one needs the table
# there measured again, and a reason in the pull request. They are set with `:=`
# so that a value given on the command line appears in the PASS/FAIL line.

BENCH_MEMORY_PEAK_MIB := 64
BENCH_MEMORY_WRITE_PEAK_MIB := 32
BENCH_MEMORY_GROWTH_MIB := 32
BENCH_MEMORY_OPS_PEAK_MIB := 32

.PHONY: bench\:memory _bench-memory

bench\:memory: ## Gate: the CLI's read and verify peak RSS on 1,000,000 shared-string rows stays under BENCH_MEMORY_PEAK_MIB, the engine's write, with and without its self-verification, under BENCH_MEMORY_WRITE_PEAK_MIB, and their growth from 100,000 rows under BENCH_MEMORY_GROWTH_MIB, and a write session of the worst ops under BENCH_MEMORY_OPS_PEAK_MIB (a member of verify)
	@$(call gate,_bench-memory,bench:memory)

# --readers names the five readers the gate checks: `--only cli` also includes the
# CLI's write and edit (plan/writes.rb), which memory.rb does not check and
# which would add their runs on 1,000,000 rows to the gate's time.
_bench-memory: fixtures\:generate _engine-cli-bin _engine-fixtures-gen-bin _bench-image
	@echo "== bench:memory: measure =="
	$(BENCH_IN_DOCKER) bundle exec ruby bench/ruby/compare.rb --only cli --readers cli_read,cli_verify,engine_write,engine_write_verified,engine_ops --books shared-100000,shared-1000000,ops-worst --out dist/bench/memory
	@echo "== bench:memory: check =="
	$(BENCH_IN_DOCKER) bundle exec ruby bench/ruby/memory.rb dist/bench/memory.json --peak-mib $(BENCH_MEMORY_PEAK_MIB) --write-peak-mib $(BENCH_MEMORY_WRITE_PEAK_MIB) --growth-mib $(BENCH_MEMORY_GROWTH_MIB) --ops-peak-mib $(BENCH_MEMORY_OPS_PEAK_MIB)
