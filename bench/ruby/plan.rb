# frozen_string_literal: true

# What compare.rb measures: the books, the readers, the command each pair runs,
# and what its output must say for the run to count.
#
# A book is named <kind>-<rows>, as `make fixtures:generate` writes it
# (fixtures/generated/<name>.xlsx): "rows" has 5 columns of values in every
# row, "shared" 3, and each has one header row, so <rows> + 1 rows hold
# 5 * (<rows> + 1) and 3 * (<rows> + 1) values. A reader that reads a book
# reads that file. The book OPS_BOOK is not a workbook but the worst session of
# ops (`ops-worst` of fixtures-gen writes its NDJSON, OPS_FILE, and the policy
# it needs, OPS_POLICY), which only cli_ops runs, as the CLI's write session
# into WRITE_DIR, from the standard input.
#
# The writers and editors of plan/writes.rb (rubyxl_write ... cli_edit) run on
# the "shared" books only: a writer writes the rows of the book, and an editor
# edits the book's workbook, into WRITE_DIR, as <book>-<reader>.xlsx. The CLI's
# write and edit (cli_write, cli_edit) read the NDJSON of `shared-ops` from the standard input (Plan.input).

require "json"
require_relative "plan/writes"

module Bench
  module Plan
    BOOKS = %w[rows-100000 rows-1000000 shared-100000 shared-1000000 ops-worst].freeze
    COLUMNS = { "rows" => 5, "shared" => 3 }.freeze

    READ_SCRIPT = File.join(__dir__, "read.rb")

    # In the order of the report's rows. `startup` names the reader whose
    # loading cost is subtracted; `label` is the report's name for the row.
    RUBY_READERS = {
      "rubyxl" => ["rubyXL", "rubyxl"],
      "roo" => ["Roo", "roo"],
      "creek" => ["Creek", "creek"],
      "xsv" => ["Xsv", "xsv"],
      "simple_xlsx_reader" => ["simple_xlsx_reader", "simple_xlsx_reader"],
      "xlsx_graft" => ["xlsx-graft Ruby SDK, read", "xlsx_graft"],
      "xlsx_graft_verify" => ["xlsx-graft Ruby SDK, verify", "xlsx_graft"]
    }.freeze
    # The readers that run a program of the engine and no Ruby (`--only cli`):
    # the CLI's read and verify and its write session of the worst ops, then
    # the CLI's write and edit (plan/writes.rb).
    CLI_READERS = {
      "cli_read" => ["xlsx-graft CLI, read", "cli"],
      "cli_verify" => ["xlsx-graft CLI, verify", "cli"],
      "cli_ops" => ["xlsx-graft CLI, write session of the worst ops", "cli"]
    }.merge(Writes::CLI).freeze
    # Writers and editors in a Ruby or Python library (Writes::LIBRARY_READERS,
    # plan/writes.rb) come between the Ruby readers and the CLI's.
    READERS = RUBY_READERS.merge(Writes::LIBRARY_READERS).merge(CLI_READERS).freeze

    # The book cli_ops runs on, the folder fixtures-gen's `ops-worst` writes
    # its session to (fixtures/generated/ is ignored by git), the session's
    # file in it and the policy file that session needs.
    OPS_BOOK = "ops-worst"
    OPS_DIR = "fixtures/generated/ops-worst"
    OPS_FILE = File.join(OPS_DIR, "ops-worst.ndjson")
    OPS_POLICY = File.join(OPS_DIR, "ops-worst-policy.json")

    # The loading-only runs, one per library: the key is the startup name.
    STARTUPS = {
      "rubyxl" => "rubyXL", "roo" => "Roo", "creek" => "Creek", "xsv" => "Xsv",
      "simple_xlsx_reader" => "simple_xlsx_reader",
      "xlsx_graft" => "xlsx-graft Ruby SDK", "cli" => "xlsx-graft CLI"
    }.merge(Writes::STARTUPS).freeze

    # Where cli_ops and the writers and editors of plan/writes.rb put the
    # workbooks they write: in fixtures/generated/, which git ignores, apart
    # from the books the readers read.
    WRITE_DIR = "fixtures/generated/written"

    module_function

    # The CLI's path, from XLSX_GRAFT_CLI (mk/bench.mk sets it from CLI_LOCAL,
    # so that the path is written in one place).
    def cli
      ENV.fetch("XLSX_GRAFT_CLI") { abort "XLSX_GRAFT_CLI is not set: it names the xlsx-graft CLI that cli_read, cli_verify, cli_ops, cli_write, cli_edit and the run that measures the CLI's loading start" }
    end

    # The fixtures-gen binary's path, from XLSX_GRAFT_FIXTURES_GEN (mk/bench.mk
    # sets it from FIXTURES_GEN_LOCAL).
    def fixtures_gen
      ENV.fetch("XLSX_GRAFT_FIXTURES_GEN") { abort "XLSX_GRAFT_FIXTURES_GEN is not set: it names the xlsx-graft-fixtures-gen binary that writes the session of `ops-worst` and its policy (cli_ops) and the NDJSON of `shared-ops` (cli_write and cli_edit)" }
    end

    # Whether `reader` runs on `book`: the writers and the editors
    # (plan/writes.rb) run on "shared" books only, and cli_ops runs on OPS_BOOK
    # alone, which no other reader runs on.
    def applies?(reader, book)
      return reader == "cli_ops" if book == OPS_BOOK
      return false if reader == "cli_ops"

      return book.start_with?("shared-") if Writes.reader?(reader)

      true
    end

    def label(reader)
      READERS.fetch(reader).first
    end

    def startup_of(reader)
      READERS.fetch(reader).last
    end

    def book_path(dir, book)
      File.join(dir, "#{book}.xlsx")
    end

    # The workbook cli_ops writes.
    def ops_output
      File.join(WRITE_DIR, "#{OPS_BOOK}.xlsx")
    end

    # [rows, values] the book must give, or nil for a name that is not a book's.
    # OPS_BOOK has no rows to count: it gives an empty pair.
    def expected_counts(book)
      return [] if book == OPS_BOOK

      kind, rows = book.match(/\A(rows|shared)-(\d+)\z/)&.captures
      return nil if kind.nil?

      [rows.to_i + 1, COLUMNS.fetch(kind) * (rows.to_i + 1)]
    end

    # The command of one run: a reading of `path`, or the loading alone when
    # `path` is nil (the startup name goes in `reader`). cli_ops runs the CLI's
    # write on the session of OPS_FILE, which it reads from its standard input,
    # under the policy of OPS_POLICY; a writer of plan/writes.rb writes `book`
    # and reads no path, and an editor of it edits the workbook at `path`.
    def command(reader, path, book = nil, write_dir: WRITE_DIR)
      return Writes.command(reader, path, book, write_dir: write_dir) if Writes.reader?(reader)

      case reader
      when "cli" then [cli, "--version"]
      when "cli_ops" then [cli, "--format", "json", "write", "--policy", OPS_POLICY, "--output", ops_output]
      when "cli_read" then [cli, "--format", "json", "read", path]
      when "cli_verify" then [cli, "--format", "json", "verify", path]
      else [RbConfig.ruby, "-rbundler/setup", READ_SCRIPT, reader, path || "--require-only"]
      end
    end

    # A lambda from the last line a run printed to whether it says the book was
    # read, or the workbook was written, or nil when nothing needs checking
    # (loading alone).
    def check(reader, book, write_dir: WRITE_DIR)
      return Writes.check(reader, book, write_dir) if Writes.reader?(reader)

      rows, cells = book && expected_counts(book)
      case reader
      when "xlsx_graft_verify", "cli_verify", "cli_ops" then ->(line) { json(line)["ok"] == true }
      when "cli_read" then ->(line) { json(line).values_at("ok", "rows") == [true, rows] }
      when "xlsx_graft" then ->(line) { json(line).values_at("ok", "rows", "cells") == [true, rows, cells] }
      else
        ->(line) { json(line).values_at("rows", "cells") == [rows, cells] }
      end
    end

    # The workbook `reader` writes for `book`, or nil for any other reader.
    # compare.rb deletes it before each run so that every run writes a new file,
    # as the first run does; try.rb deletes it so that its check of the workbook
    # never reads a file an earlier run wrote.
    def output(reader, book, write_dir: WRITE_DIR)
      return ops_output if reader == "cli_ops"

      Writes.reader?(reader) ? Writes.output(reader, book, write_dir) : nil
    end

    # The file the run reads from its standard input, or nil.
    def input(reader, book, ops_dir: Writes::SHARED_OPS_DIR)
      return OPS_FILE if reader == "cli_ops"

      Writes.reader?(reader) ? Writes.input(reader, book, ops_dir) : nil
    end

    # The parsed line, or an empty Hash when it is not JSON.
    def json(line)
      parsed = JSON.parse(line.to_s)
      parsed.is_a?(Hash) ? parsed : {}
    rescue JSON::ParserError
      {}
    end
  end
end
