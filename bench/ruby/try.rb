# frozen_string_literal: true

# Runs every writer and every editor of the benchmarks once on a small
# workbook and checks what each wrote, so that a script (write.rb, edit.rb,
# python/write.py, python/edit.py) or the engine's session (fixtures-gen's
# `shared-ops`) that does not do what the others do is reported as FAIL before
# a benchmark is run on it. `make bench:try` runs it in the benchmark image.
#
#   ruby try.rb <rows> <dir>
#
# Each run is the command compare.rb measures: the command, the standard input
# and the check of its last line come from plan.rb (Plan.command, Plan.input,
# Plan.check), and the path it writes from Plan.output. The readers are the
# writers rubyxl_write, caxlsx_write, fast_excel_write, openpyxl_write and
# cli_write, and the editors rubyxl_edit, openpyxl_edit and cli_edit, on the
# book shared-<rows>.
#
# <dir> (created if it does not exist) gets the files of the run: the
# workbook fixtures-gen writes with rust_xlsxwriter (shared-<rows>.xlsx, which
# the editors edit), the two NDJSON files of `shared-ops` (the CLI's inputs)
# and, in <dir>/out/, the workbook each writer and editor wrote.
#
# A run passes when the exit status is 0, Plan.check accepts the last line it
# prints (the path it was given; for the CLI, a report that says ok), and the
# workbook read back with the CLI's `read --format json` has <rows> + 1 rows
# (the header and the data rows) of which every value is the one `shared-ops`
# writes: the header, then k and the two strings of each row k, and, for an
# editor, -1 in column A of the sheet's row <rows> / 2 + 1. One line per run,
# `PASS <reader>` or `FAIL <reader>: <why>`, and one line, PASS or FAIL, for
# whether openpyxl has lxml (as its documentation recommends for write-only
# mode). The loading of each of the six libraries alone (their script with
# --require-only, the startup that report.rb subtracts) runs once too: a line
# `PASS startup <reader>` when it exits 0. The exit status is 1 when any line is
# FAIL.
#
# <rows> is at least 2: with 1 row the sheet's row 1 / 2 + 1 that the edit
# writes in is row 1, the header row.
#
# The CLI and fixtures-gen are found through XLSX_GRAFT_CLI and
# XLSX_GRAFT_FIXTURES_GEN, and the Python interpreter through BENCH_PYTHON.

require "fileutils"
require "json"
require "open3"
require_relative "plan"

READERS = %w[
  rubyxl_write caxlsx_write fast_excel_write openpyxl_write cli_write
  rubyxl_edit openpyxl_edit cli_edit
].freeze
abort "try.rb's READERS differ from Bench::Plan::Writes::READERS: #{READERS.sort} and #{Bench::Plan::Writes::READERS.keys.sort}" unless READERS.sort == Bench::Plan::Writes::READERS.keys.sort

usage = "usage: try.rb <rows> <dir>"
rows_arg, dir, extra = ARGV
abort usage if rows_arg.nil? || dir.nil? || !extra.nil?
abort "rows must be at least 2, not #{rows_arg.inspect}" unless rows_arg.match?(/\A[2-9]\z|\A[1-9][0-9]+\z/)

ROWS = rows_arg.to_i
CLI = ENV.fetch("XLSX_GRAFT_CLI") { abort "XLSX_GRAFT_CLI is not set" }
GEN = ENV.fetch("XLSX_GRAFT_FIXTURES_GEN") { abort "XLSX_GRAFT_FIXTURES_GEN is not set" }
PYTHON = ENV.fetch("BENCH_PYTHON") { abort "BENCH_PYTHON is not set" }
EDITED = ROWS / 2 + 1 # the sheet's row the edit writes in

def first_string(row)
  format("row %07d: the first of two strings in the row", row)
end

def second_string(row)
  format("row %07d: the second of two strings in the row", row)
end

# What a row of the workbook read back holds, as the cells' values.
def expected_row(sheet_row, edited:)
  return %w[number first second] if sheet_row == 1

  data = sheet_row - 1
  [edited && sheet_row == EDITED ? -1 : data, first_string(data), second_string(data)]
end

# Runs a command; returns [stdout, why it failed or nil].
def run(*command, **options)
  stdout, stderr, status = Open3.capture3(*command, **options)
  return [stdout, nil] if status.success?

  [stdout, "exit #{status.exitstatus}: #{stderr.lines.last&.strip || stdout.lines.last&.strip}"]
end

# The Hash `text` holds as JSON, or nil when it is empty, not JSON, or JSON of
# another kind.
def parse_json(text)
  parsed = JSON.parse(text)
  parsed.is_a?(Hash) ? parsed : nil
rescue JSON::ParserError
  nil
end

# The rows the CLI reads from the first sheet of `path`: [rows, nil], or
# [nil, why] when it does not read them.
def read_back(path)
  stdout, failure = run(CLI, "--format", "json", "read", path)
  return [nil, "read: #{failure}"] if failure

  lines = stdout.lines.map { |line| parse_json(line) }
  return [nil, "read: not JSON Lines: #{stdout[0, 200].inspect}"] if lines.empty? || lines.any?(&:nil?)

  finish = lines.pop
  return [nil, "read: #{finish.inspect}"] unless finish["ok"] && finish["rows"] == lines.length

  [lines.map { |row| row["cells"].map { |cell| cell["value"] } }, nil]
end

# Why the workbook at `path` does not hold the expected rows, or nil when it
# does. The workbook is read with the CLI, and every value of every row is
# compared with the expected one.
def check(path, edited:)
  return "#{path} was not written" unless File.file?(path)

  rows, failure = read_back(path)
  return failure if failure
  return "#{rows.length} rows, not #{ROWS + 1}" unless rows.length == ROWS + 1

  (1..ROWS + 1).each do |sheet_row|
    want = expected_row(sheet_row, edited: edited)
    got = rows[sheet_row - 1]
    return "row #{sheet_row} is #{got.inspect}, not #{want.inspect}" unless got == want
  end
  nil
end

FileUtils.mkdir_p(File.join(dir, "out"))
book = "shared-#{ROWS}"
source = Bench::Plan.book_path(dir, book)
out_dir = File.join(dir, "out")
[[GEN, dir, book], [GEN, "shared-ops", dir, book]].each do |command|
  _, failure = run(*command)
  abort "#{command.join(' ')}: #{failure}" if failure
end

failed = false
# The loading of each library alone (the startup report.rb subtracts) must exit 0.
Bench::Plan::Writes::LIBRARIES.each_key do |startup|
  _, failure = run(*Bench::Plan.command(startup, nil))
  failed ||= !failure.nil?
  puts failure ? "FAIL startup #{startup}: #{failure}" : "PASS startup #{startup}"
end
READERS.each do |reader|
  out = Bench::Plan.output(reader, book, write_dir: out_dir)
  FileUtils.rm_f(out)
  command = Bench::Plan.command(reader, source, book, write_dir: out_dir)
  input = Bench::Plan.input(reader, book, ops_dir: dir)
  stdout, failure = run(*command, **(input ? { stdin_data: File.binread(input) } : {}))
  last = stdout.to_s.lines.last.to_s.strip
  failure ||= "last line #{last.inspect} is not accepted by Plan.check" unless Bench::Plan.check(reader, book, write_dir: out_dir).call(last)
  failure ||= check(out, edited: reader.end_with?("_edit"))
  failed ||= !failure.nil?
  puts failure ? "FAIL #{reader}: #{failure}" : "PASS #{reader}"
end
# openpyxl uses lxml when it is installed; the benchmark means it to.
_, failure = run(PYTHON, "-c", "import sys, openpyxl; sys.exit(0 if openpyxl.LXML else " \
                            "'openpyxl.LXML is False: openpyxl does not use lxml')")
failed ||= !failure.nil?
puts failure ? "FAIL openpyxl has lxml: #{failure}" : "PASS openpyxl has lxml"
exit(failed ? 1 : 0)
