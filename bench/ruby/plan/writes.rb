# frozen_string_literal: true

# The readers of plan.rb that write a workbook: the writers (rubyxl_write,
# caxlsx_write, fast_excel_write, openpyxl_write, cli_write) and the editors
# (rubyxl_edit, openpyxl_edit, cli_edit). All of them run on a "shared" book,
# shared-<rows> (see plan.rb). A writer writes the rows of the book that
# `xlsx-graft-fixtures-gen shared-ops` describes, and an editor writes the
# book's workbook with one cell changed, to OUT = <write_dir>/<book>-<reader>.xlsx:
#
# - A library reader runs a script (write.rb, edit.rb, python/write.py,
#   python/edit.py) of its library:
#     write: <script> <library> <rows> OUT
#     edit:  <script> <library> <rows> BOOK OUT   (BOOK is the workbook it edits)
#   The script prints OUT as its last line, and the run's check compares the
#   script's last line with OUT.
#   Loading the library alone is a startup of its own, named like the reader:
#   the script run with --require-only.
# - cli_write and cli_edit run the CLI's `write`, which reads the NDJSON that
#   `shared-ops` writes into ops_dir from the standard input: <book>.ndjson to
#   write the workbook, and <book>-edit.ndjson to edit BOOK. Its last line is a
#   JSON report, and the run's check requires its `ok` to be true. The CLI's time includes
#   reading and parsing the NDJSON of `shared-ops` and verifying the workbook it
#   wrote.

require "rbconfig"

module Bench
  module Plan
    module Writes
      # Where `shared-ops` writes the NDJSON of each shared book (fixtures/generated/
      # is ignored by git).
      SHARED_OPS_DIR = "fixtures/generated/shared-ops"

      RUBY_DIR = File.expand_path("..", __dir__)
      PYTHON_DIR = File.expand_path("../../python", __dir__)

      # reader => [label, startup, script, library]. The CLI's readers have no
      # script, and run the startup `cli`.
      LIBRARIES = {
        "rubyxl_write" => ["rubyXL, write", "rubyxl_write", "write.rb", "rubyxl"],
        "caxlsx_write" => ["caxlsx, write", "caxlsx_write", "write.rb", "caxlsx"],
        "fast_excel_write" => ["fast_excel, write (constant_memory)", "fast_excel_write", "write.rb", "fast_excel"],
        "openpyxl_write" => ["openpyxl, write (write_only)", "openpyxl_write", "write.py", "openpyxl"],
        "rubyxl_edit" => ["rubyXL, edit", "rubyxl_edit", "edit.rb", "rubyxl"],
        "openpyxl_edit" => ["openpyxl, edit", "openpyxl_edit", "edit.py", "openpyxl"]
      }.freeze
      CLI = {
        "cli_write" => ["xlsx-graft CLI, write + self-verify", "cli"],
        "cli_edit" => ["xlsx-graft CLI, edit + self-verify", "cli"]
      }.freeze
      # reader => [label, startup], the library ones and then the CLI's.
      LIBRARY_READERS = LIBRARIES.transform_values { |v| v.first(2) }.freeze
      READERS = LIBRARY_READERS.merge(CLI).freeze

      # The loading-only runs: the key is the startup name (the reader's name).
      STARTUPS = {
        "rubyxl_write" => "rubyXL, write.rb", "caxlsx_write" => "caxlsx, write.rb",
        "fast_excel_write" => "fast_excel, write.rb", "openpyxl_write" => "openpyxl, write.py",
        "rubyxl_edit" => "rubyXL, edit.rb", "openpyxl_edit" => "openpyxl, edit.py"
      }.freeze

      module_function

      def reader?(reader)
        READERS.key?(reader)
      end

      def edit?(reader)
        reader.end_with?("_edit")
      end

      # The workbook `reader` writes for `book`.
      def output(reader, book, write_dir)
        File.join(write_dir, "#{book}-#{reader}.xlsx")
      end

      # The file the run reads from its standard input, or nil for a library.
      def input(reader, book, ops_dir)
        return nil unless CLI.key?(reader)

        File.join(ops_dir, edit?(reader) ? "#{book}-edit.ndjson" : "#{book}.ndjson")
      end

      # The command of a run: of `reader` writing (or editing `path`) `book`, or,
      # when `book` is nil, of loading the library alone.
      def command(reader, path, book, write_dir:)
        return cli_command(reader, path, book, write_dir) if CLI.key?(reader)

        _, _, script, library = LIBRARIES.fetch(reader)
        return [*interpreter(script), script_path(script), library, "--require-only"] if book.nil?

        out = output(reader, book, write_dir)
        [*interpreter(script), script_path(script), library, rows(book), *(edit?(reader) ? [path] : []), out]
      end

      def cli_command(reader, path, book, write_dir)
        out = output(reader, book, write_dir)
        edit?(reader) ? [Plan.cli, "--format", "json", "write", path, "--output", out] : [Plan.cli, "--format", "json", "write", "--output", out]
      end

      # A lambda from the last line a run printed to whether it says the
      # workbook was written, or nil when `book` is nil (the loading alone, which
      # nothing checks).
      def check(reader, book, write_dir)
        return nil if book.nil?
        return ->(line) { Plan.json(line)["ok"] == true } if CLI.key?(reader)

        out = output(reader, book, write_dir)
        ->(line) { line == out }
      end

      # The number of rows of "shared-<rows>".
      def rows(book)
        book[/\Ashared-(\d+)\z/, 1] || abort("not a shared book: #{book.inspect}")
      end

      def interpreter(script)
        return [RbConfig.ruby, "-rbundler/setup"] if script.end_with?(".rb")

        [ENV.fetch("BENCH_PYTHON") { abort "BENCH_PYTHON is not set: it names the Python that runs write.py and edit.py (openpyxl_write, openpyxl_edit)" }]
      end

      def script_path(script)
        File.join(script.end_with?(".rb") ? RUBY_DIR : PYTHON_DIR, script)
      end
    end
  end
end
