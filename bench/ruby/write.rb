# frozen_string_literal: true

# One measured run: write the shared workbook with one Ruby xlsx gem and print
# the path of the workbook it wrote, so that make bench:try (and compare.rb
# later) can tell a writer that wrote the book from one that did not.
#
#   ruby write.rb <writer> <rows> <out.xlsx>
#   ruby write.rb <writer> --require-only
#
# Writers: rubyxl, caxlsx and fast_excel. The workbook is the one
# `xlsx-graft-fixtures-gen shared-ops` writes the operations of: one sheet
# `Data` whose first row is "number", "first", "second" and whose data row k,
# for k from 1 to <rows> (the sheet's row k + 1), holds the integer k and the
# two strings
#   format("row %07d: the first of two strings in the row", k)
#   format("row %07d: the second of two strings in the row", k)
#
# Each writer is used the way that keeps its memory lowest for a workbook of
# many rows: write.rb keeps no row, and fast_excel is opened in
# constant_memory mode. rubyXL keeps every cell in memory, and caxlsx every
# row, whatever write.rb does; that is what the benchmark measures.
# --require-only loads the writer's library and writes nothing: the cost of
# starting the writer, for a measurement to subtract from the measurement of a
# write.
#
# On success the last line of the output is <out.xlsx> and the exit status is
# 0; an unknown writer or a wrong number of arguments aborts (non-zero).

HEADER = %w[number first second].freeze

# The data row k as the values of its three cells.
def data_row(row)
  [
    row,
    format("row %07d: the first of two strings in the row", row),
    format("row %07d: the second of two strings in the row", row)
  ]
end

# Each writer: the library to load, and how to write `rows` data rows to `out`.
WRITERS = {
  "rubyxl" => {
    load: -> { require "rubyXL" },
    write: lambda do |rows, out|
      workbook = RubyXL::Workbook.new
      sheet = workbook.worksheets[0]
      sheet.sheet_name = "Data"
      HEADER.each_with_index { |title, column| sheet.add_cell(0, column, title) }
      (1..rows).each do |row|
        data_row(row).each_with_index { |value, column| sheet.add_cell(row, column, value) }
      end
      workbook.write(out)
    end
  },
  "caxlsx" => {
    load: -> { require "caxlsx" },
    write: lambda do |rows, out|
      package = Axlsx::Package.new
      package.workbook.add_worksheet(name: "Data") do |sheet|
        sheet.add_row(HEADER)
        (1..rows).each { |row| sheet.add_row(data_row(row)) }
      end
      package.serialize(out)
    end
  },
  "fast_excel" => {
    load: -> { require "fast_excel" },
    write: lambda do |rows, out|
      workbook = FastExcel.open(out, constant_memory: true)
      sheet = workbook.add_worksheet("Data")
      sheet.append_row(HEADER)
      (1..rows).each { |row| sheet.append_row(data_row(row)) }
      workbook.close
    end
  }
}.freeze

writer, rows, out = ARGV
abort "usage: write.rb <writer> <rows> <out.xlsx>|--require-only" if writer.nil? || rows.nil?

spec = WRITERS.fetch(writer) { abort "unknown writer #{writer.inspect}" }
spec.fetch(:load).call
unless rows == "--require-only"
  abort "usage: write.rb <writer> <rows> <out.xlsx>|--require-only" if out.nil? || ARGV.length != 3
  abort "rows must be a positive integer, not #{rows.inspect}" unless rows.match?(/\A[1-9][0-9]*\z/)

  spec.fetch(:write).call(rows.to_i, out)
  puts out
end
