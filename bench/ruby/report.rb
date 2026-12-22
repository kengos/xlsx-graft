# frozen_string_literal: true

# The report of a compare.rb run, from the Hash it collected:
#
#   { "conditions" => {...}, "runs" => 3, "timeout_seconds" => 1800,
#     "memory_limit_gib" => 8, "results" => [ { "book" => "rows-100000",
#       "reader" => "rubyxl", "status" => "ok", "exit" => nil,
#       "rss_max_kib" => 421888, "seconds_median" => 12.3, "runs" => [...] } ] }
#
# "exit" is nil when every run of the pair is ok, else the exit status of the
# first run that is not.
#
# A result of a loading-only run has "book" => "startup" and a startup name
# (Plan::STARTUPS) as its "reader". `json` writes the Hash as it is; `markdown`
# writes the conditions, then a table of the readings of each kind (Reading and
# verifying, Writing, Editing: a row for each reader, a column for each book
# one of the table's readers has a result on; a table with no result is not
# printed) and one of the loading alone. A reading's cell is its
# peak memory, in brackets what it adds to the reader's loading alone, and its
# median time: `412 MiB (+380) · 12.3 s`.

require "json"
require_relative "plan"

module Bench
  module Report
    STARTUP = "startup"

    module_function

    def json(data)
      "#{JSON.pretty_generate(data)}\n"
    end

    # Each table of the report, in the report's order: its heading, and a lambda
    # that says whether a reader belongs to the table. A table with no result is
    # not printed.
    TABLES = [
      ["Reading and verifying", ->(r) { !write?(r) && !edit?(r) }],
      ["Writing", ->(r) { write?(r) }],
      ["Editing", ->(r) { edit?(r) }]
    ].freeze

    def write?(reader)
      reader.end_with?("_write") || %w[engine_write engine_write_verified engine_ops].include?(reader)
    end

    def edit?(reader)
      Plan::Writes.edit?(reader)
    end

    def markdown(data)
      results = data.fetch("results")
      readers = results.reject { |r| r["book"] == STARTUP }.map { |r| r["reader"] }.uniq
      readers = readers.sort_by { |r| Plan::READERS.keys.index(r) }
      [
        "# xlsx-graft benchmark\n",
        conditions(data["conditions"]),
        tables(data, results, readers),
        "## Loading alone\n",
        "Peak memory and median time of loading the reader's library (the CLI: `--version`; the engine's writes: writing one row, without the check; " \
        "the library writers and editors: their script with `--require-only`).\n",
        loading(data)
      ].join("\n")
    end

    # Each table of TABLES that has a result: the readers of the table, and a
    # column for each book one of them has a result on.
    def tables(data, results, readers)
      TABLES.filter_map do |heading, member|
        in_table = readers.select(&member)
        books = results.select { |r| in_table.include?(r["reader"]) && r["book"] != STARTUP }.map { |r| r["book"] }.uniq
        next if books.empty?

        [
          "## #{heading}\n",
          "Peak memory (in brackets: what it adds to the reader's loading alone) and median time of " \
          "#{data["runs"]} runs, each allowed #{duration(data["timeout_seconds"])} " \
          "and #{data["memory_limit_gib"]} GiB.#{output_note(heading, in_table)}\n",
          readings(data, books, in_table)
        ].join("\n")
      end.join("\n")
    end

    # What the table's readings print or write, as sentences, for the readers
    # the table holds.
    def output_note(heading, readers)
      case heading
      when "Writing" then writing_note(readers)
      when "Editing" then editing_note(readers)
      else reading_note(readers)
      end
    end

    # The CLI's read always; the Ruby readers' part only when a Ruby reader is
    # in the table.
    def reading_note(readers)
      ruby = readers.any? { |r| Plan::RUBY_READERS.key?(r) }
      note = " The CLI's read writes every row as a JSON line to a file"
      note += "; the Ruby readers print only the counts" if ruby
      "#{note}."
    end

    # Every writer writes the same rows; the mode of each library and what the
    # CLI's and the engine's time include.
    def writing_note(readers)
      note = +""
      # engine_ops runs on ops-worst, not on a shared-<rows> book.
      if readers.any? { |r| r != "engine_ops" }
        every = readers.include?("engine_ops") ? "Every writer but the engine's write session of the worst ops" : "Every writer"
        note << " #{every} writes the workbook of a shared-<rows> book: a header row and <rows> rows of one number and two strings."
      end
      note += " rubyXL writes with RubyXL::Workbook and its default options." if readers.include?("rubyxl_write")
      note += " caxlsx writes with Axlsx::Package and its default options (use_shared_strings false)." if readers.include?("caxlsx_write")
      note += " fast_excel is used in constant_memory mode." if readers.include?("fast_excel_write")
      note += " openpyxl is used in write_only mode (with lxml)." if readers.include?("openpyxl_write")
      note += " The CLI's write reads and parses the NDJSON of the rows and verifies the workbook it wrote before it keeps it, both inside its time." if readers.include?("cli_write")
      note += " The engine's write calls the engine's writer from fixtures-gen on rows it builds in the process, with no NDJSON to parse." if readers.include?("engine_write")
      note += " The engine's write + self-verify does the same, then verifies the file it wrote before it keeps it." if readers.include?("engine_write_verified")
      note += " The engine's write session of the worst ops runs the NDJSON of ops-worst (lines of nearly 1 MiB that would take the most memory for a parser that builds a tree of JSON values of each line) as a write session." if readers.include?("engine_ops")
      note
    end

    def editing_note(readers)
      note = " Every editor opens the workbook of a shared-<rows> book, sets column A of the sheet's row <rows> / 2 + 1 to -1 and saves it to another file."
      note += " rubyXL parses the whole workbook with RubyXL::Parser.parse and sets the cell with change_contents." if readers.include?("rubyxl_edit")
      note += " openpyxl loads the whole workbook with load_workbook (not read_only) and sets the cell." if readers.include?("openpyxl_edit")
      note += " The CLI runs open, cell and save on the NDJSON it reads, and verifies the workbook it saved, inside its time." if readers.include?("cli_edit")
      note
    end

    # Minutes when the seconds are a whole number of minutes, else seconds.
    def duration(seconds)
      (seconds % 60).zero? ? "#{seconds / 60} min" : "#{seconds} s"
    end

    def conditions(conditions)
      lines = conditions.map { |name, value| "- #{name}: #{value}" }
      "## Conditions\n\n#{lines.join("\n")}\n"
    end

    def readings(data, books, readers)
      results = data.fetch("results")
      startups = results.select { |r| r["book"] == STARTUP }
      header = ["Reader", *books]
      rows = readers.map do |reader|
        cells = books.map do |book|
          result = results.find { |r| r["book"] == book && r["reader"] == reader }
          result ? cell(data, result, startup_for(startups, reader)) : "-"
        end
        [Plan.label(reader), *cells]
      end
      "#{table(header, rows)}\n"
    end

    def loading(data)
      startups = data.fetch("results").select { |r| r["book"] == STARTUP }
      rows = startups.map { |s| [Plan::STARTUPS.fetch(s["reader"]), cell(data, s, nil)] }
      "#{table(["Library", "Loading"], rows)}\n"
    end

    # The startup result of the library `reader` loads, if one was measured.
    def startup_for(startups, reader)
      startups.find { |s| s["reader"] == Plan.startup_of(reader) }
    end

    def cell(data, result, startup)
      case result["status"]
      when "timeout" then "timed out (#{duration(data["timeout_seconds"])})"
      when "oom" then "killed past #{data["memory_limit_gib"]} GiB"
      when "mismatch" then "wrong values"
      when "failed" then failed(result)
      when "ok" then measured(result, startup)
      else result["status"].to_s
      end
    end

    # A failed pair's exit status; a run that exited 0 without a GNU time report
    # has the reason in its runs.
    def failed(result)
      return "failed (exit #{result["exit"]})" unless result["exit"].nil? || result["exit"].zero?

      "failed (#{result["runs"]&.find { |r| r["report"] }&.fetch("report", nil) || "exit 0"})"
    end

    def measured(result, startup)
      return "-" if result["rss_max_kib"].nil? || result["seconds_median"].nil?

      mib = (result["rss_max_kib"] / 1024.0).round
      base = startup && startup["status"] == "ok" ? startup["rss_max_kib"] : nil
      added = base ? " (+#{mib - (base / 1024.0).round})" : ""
      format("%<mib>d MiB%<added>s · %<seconds>.1f s", mib: mib, added: added, seconds: result["seconds_median"])
    end

    def table(header, rows)
      lines = [header, header.map { "---" }, *rows].map { |row| "| #{row.join(" | ")} |" }
      lines.join("\n")
    end
  end
end
