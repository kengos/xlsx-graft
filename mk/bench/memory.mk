# bench:memory — the gate on the peak memory of the CLI's read, verify and write (a new workbook and an edit), and of its write session of the worst ops
#
# Unlike the rest of bench (mk/bench.mk), a gate and a member of `verify` and
# of `ci:matrix`: it prints one PASS/FAIL line, exits non-zero on FAIL and keeps
# its log in .make-logs/. It checks peak memory, never time, which changes with
# the machine and the day; a run that fails, that reads the wrong number of
# rows, or whose report does not say `"ok": true` fails it too.
#
# It runs the CLI's `read`, `verify` and `write` (cli_write writes a new
# workbook, cli_edit edits the shared one) on
# fixtures/generated/shared-100000.xlsx and shared-1000000.xlsx (written by
# fixtures:generate; `write` reads, from its standard input, the NDJSON that
# fixtures-gen's `shared-ops` writes, and verifies the workbook it writes
# before it keeps it), through bench/ruby/compare.rb: three runs each,
# the largest peak RSS of the runs by GNU `/usr/bin/time -v`, in the same
# container as bench:cli (30 minutes, 8 GiB). bench/ruby/memory.rb then checks
# the result against two promises for each reader (cli_read, cli_verify,
# cli_write and cli_edit):
#
# 1. The peak on 1,000,000 rows is at most BENCH_MEMORY_PEAK_MIB (for the
#    reads), BENCH_MEMORY_WRITE_PEAK_MIB (for cli_write) or
#    BENCH_MEMORY_EDIT_PEAK_MIB (for cli_edit).
# 2. The peak on 1,000,000 rows is at most the peak on 100,000 rows plus
#    BENCH_MEMORY_GROWTH_MIB, the default sharedStringsSpillBytes: the shared
#    strings table may grow up to that before it moves to a temporary file.
#
# BENCH_MEMORY_WRITE_PEAK_MIB and BENCH_MEMORY_EDIT_PEAK_MIB are chosen the way
# the other limits are, from the measurements in docs/benchmarks.md.
#
# The third promise is about reading the lines of a write session, which the
# rows do not test: compare.rb has `xlsx-graft-fixtures-gen ops-worst` write a
# session of NDJSON (create, 8 sheets and, in each, lines of nearly 1 MiB, the
# most a line may take, whose parsing into a tree of JSON values would take
# the most memory: lines of rows with no cell, rows of 16,384 cells, rows of
# 16,384 strings written as escapes, and cells of strings of 32,767 characters
# written as \uXXXX escapes; a `style` op and a `setDefinedName` op of about
# the same size; save) and the policy it needs (`ops-worst-policy.json`:
# maxFormulaBytes raised to 1 MiB), and runs it with the CLI's `write --policy`
# (the session on the standard input, the default limits) as the reader cli_ops
# on the book ops-worst, three runs. memory.rb checks that its peak is at most
# BENCH_MEMORY_OPS_PEAK_MIB. A tree of JSON values (dozens of times the line)
# would take more than BENCH_MEMORY_OPS_PEAK_MIB.
#
# A session holds its links and notes until it saves, so those are measured apart:
# `ops-worst` also writes `links-worst.ndjson` (create, a sheet, 65,530
# `hyperlink` ops, the most a session takes, whose texts take nearly the 15 MiB
# they may, and save), the reader cli_links runs it the same way, and its peak is
# at most BENCH_MEMORY_LINKS_PEAK_MIB. It writes `notes-worst.ndjson` too (create,
# a sheet, 65,536 `note` ops, the most a session takes, each with an author of its
# own, which take the 15 MiB, and save), for the reader cli_notes, whose peak is at
# most BENCH_MEMORY_NOTES_PEAK_MIB.
#
# The limits are described in docs/benchmarks.md. Changing one needs the table
# there measured again, and a reason in the pull request. They are set with `:=`
# so that a value given on the command line appears in the PASS/FAIL line.

BENCH_MEMORY_PEAK_MIB := 64
BENCH_MEMORY_WRITE_PEAK_MIB := 32
BENCH_MEMORY_EDIT_PEAK_MIB := 32
BENCH_MEMORY_GROWTH_MIB := 32
BENCH_MEMORY_OPS_PEAK_MIB := 32
BENCH_MEMORY_LINKS_PEAK_MIB := 80
BENCH_MEMORY_NOTES_PEAK_MIB := 64

.PHONY: bench\:memory _bench-memory

bench\:memory: ## Gate: the CLI's read and verify peak RSS on 1,000,000 shared-string rows stays under BENCH_MEMORY_PEAK_MIB, its write under BENCH_MEMORY_WRITE_PEAK_MIB, its edit under BENCH_MEMORY_EDIT_PEAK_MIB, their growth from 100,000 rows under BENCH_MEMORY_GROWTH_MIB, its write session of the worst ops under BENCH_MEMORY_OPS_PEAK_MIB, its write session of the most links under BENCH_MEMORY_LINKS_PEAK_MIB, and that of the most notes under BENCH_MEMORY_NOTES_PEAK_MIB (a member of verify)
	@$(call gate,_bench-memory,bench:memory)

_bench-memory: fixtures\:generate _engine-cli-bin _engine-fixtures-gen-bin _bench-image
	@echo "== bench:memory: measure =="
	$(BENCH_IN_DOCKER) bundle exec ruby bench/ruby/compare.rb --only cli --books shared-100000,shared-1000000,ops-worst,links-worst,notes-worst --out dist/bench/memory
	@echo "== bench:memory: check =="
	$(BENCH_IN_DOCKER) bundle exec ruby bench/ruby/memory.rb dist/bench/memory.json --peak-mib $(BENCH_MEMORY_PEAK_MIB) --write-peak-mib $(BENCH_MEMORY_WRITE_PEAK_MIB) --edit-peak-mib $(BENCH_MEMORY_EDIT_PEAK_MIB) --growth-mib $(BENCH_MEMORY_GROWTH_MIB) --ops-peak-mib $(BENCH_MEMORY_OPS_PEAK_MIB) --links-peak-mib $(BENCH_MEMORY_LINKS_PEAK_MIB) --notes-peak-mib $(BENCH_MEMORY_NOTES_PEAK_MIB)
