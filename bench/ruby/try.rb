# frozen_string_literal: true

# Runs every writer and every editor of the benchmarks once on a small
# workbook and checks what each wrote, so that a script (write.rb, edit.rb,
# python/write.py, python/edit.py) or the engine's session (fixtures-gen's
# `shared-ops`) that does not do what the others do is reported as FAIL before
# a benchmark is run on it. `make bench:try` runs it in the benchmark image.
#
#   ruby try.rb <rows> <dir>
#
# <dir> (created if it does not exist) gets the files of the run: the
# workbook fixtures-gen writes with rust_xlsxwriter (shared-<rows>.xlsx, which
# the editors edit), the two NDJSON files of `shared-ops` and, in <dir>/out/,
# the workbook each writer and editor wrote. The writers are rubyxl, caxlsx and
# fast_excel (write.rb), openpyxl (python/write.py) and the CLI's `write` with
# the NDJSON; the editors are rubyxl (edit.rb), openpyxl (python/edit.py) and
# the CLI's `write` over shared-<rows>.xlsx with the edit NDJSON.
#
# A run passes when the exit status is 0, the last line a script prints is the
# path it was given (for the CLI, its report says ok), and the workbook read
# back with the CLI's `read --format json` has <rows> + 1 rows (the header and
# the data rows) holding the values `shared-ops` writes: the header, the last
# row, and, for an editor, -1 in column A of the sheet's row <rows> / 2 + 1 and
# the value of that row's other columns as they were. One line per run, PASS or
# FAIL and why, and one line, PASS or FAIL, for whether openpyxl has lxml (as
# its documentation recommends for write-only mode). The exit status is 1 when
# any line is FAIL.
#
# <rows> is at least 2: with 1 row the sheet's row 1 / 2 + 1 that the edit
# writes in is row 1, the header row.
#
# The CLI and fixtures-gen are found through XLSX_GRAFT_CLI and
# XLSX_GRAFT_FIXTURES_GEN, and the Python interpreter through BENCH_PYTHON.

require "fileutils"
require "json"
require "open3"

HERE = __dir__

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
# does. The workbook is read with the CLI, and rows 1, 2, the edited row and
# the last row are checked.
def check(path, edited:)
  return "#{path} was not written" unless File.file?(path)

  rows, failure = read_back(path)
  return failure if failure
  return "#{rows.length} rows, not #{ROWS + 1}" unless rows.length == ROWS + 1

  [1, 2, EDITED, ROWS + 1].uniq.each do |sheet_row|
    want = expected_row(sheet_row, edited: edited)
    got = rows[sheet_row - 1]
    return "row #{sheet_row} is #{got.inspect}, not #{want.inspect}" unless got == want
  end
  nil
end

FileUtils.mkdir_p(File.join(dir, "out"))
book = "shared-#{ROWS}"
source = File.join(dir, "#{book}.xlsx")
write_ndjson = File.join(dir, "#{book}.ndjson")
edit_ndjson = File.join(dir, "#{book}-edit.ndjson")
[[GEN, dir, book], [GEN, "shared-ops", dir, book]].each do |command|
  _, failure = run(*command)
  abort "#{command.join(' ')}: #{failure}" if failure
end

# [what ran, the command, the options of its run, the path it writes, edited?]
runs = []
{ "rubyxl" => "ruby", "caxlsx" => "ruby", "fast_excel" => "ruby", "openpyxl" => "python" }.each do |writer, language|
  out = File.join(dir, "out", "write-#{writer}.xlsx")
  script = language == "ruby" ? ["ruby", File.join(HERE, "write.rb")] : [PYTHON, File.join(HERE, "../python/write.py")]
  runs << ["write #{writer}", [*script, writer, ROWS.to_s, out], {}, out, false]
end
out = File.join(dir, "out", "write-cli.xlsx")
runs << ["write cli", [CLI, "--format", "json", "write", "--output", out], { stdin_data: File.binread(write_ndjson) }, out, false]
{ "rubyxl" => "ruby", "openpyxl" => "python" }.each do |editor, language|
  out = File.join(dir, "out", "edit-#{editor}.xlsx")
  script = language == "ruby" ? ["ruby", File.join(HERE, "edit.rb")] : [PYTHON, File.join(HERE, "../python/edit.py")]
  runs << ["edit #{editor}", [*script, editor, ROWS.to_s, source, out], {}, out, true]
end
out = File.join(dir, "out", "edit-cli.xlsx")
runs << ["edit cli", [CLI, "--format", "json", "write", source, "--output", out], { stdin_data: File.binread(edit_ndjson) }, out, true]

failed = false
runs.each do |name, command, options, out, edited|
  FileUtils.rm_f(out)
  stdout, failure = run(*command, **options)
  failure ||= "last line #{stdout.lines.last.inspect}, not #{out}" if command.first != CLI && stdout.lines.last&.strip != out
  failure ||= "report #{stdout[0, 200].inspect}" if command.first == CLI && parse_json(stdout)&.fetch("ok", nil) != true
  failure ||= check(out, edited: edited)
  failed ||= !failure.nil?
  puts failure ? "FAIL #{name}: #{failure}" : "PASS #{name}"
end
# openpyxl uses lxml when it is installed; the benchmark means it to.
_, failure = run(PYTHON, "-c", "import sys, openpyxl; sys.exit(0 if openpyxl.LXML else " \
                            "'openpyxl.LXML is False: openpyxl does not use lxml')")
failed ||= !failure.nil?
puts failure ? "FAIL openpyxl has lxml: #{failure}" : "PASS openpyxl has lxml"
exit(failed ? 1 : 0)
