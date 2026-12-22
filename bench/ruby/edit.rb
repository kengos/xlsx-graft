# frozen_string_literal: true

# One measured run: open the shared workbook (see write.rb) with a Ruby xlsx
# gem, write -1 in column A of the sheet's row <rows> / 2 + 1 of the sheet
# `Data` (integer division: row 50001 of 100000 rows) and save the workbook to
# another path, then print that path.
#
#   ruby edit.rb <editor> <rows> <in.xlsx> <out.xlsx>
#   ruby edit.rb <editor> --require-only
#
# Editors: rubyxl. <rows> is at least 2 (with 1 the sheet's row 1 / 2 + 1 is the
# header row). The data rows hold 1 to <rows>, so -1 is a value no row had.
# The edit is the one `xlsx-graft-fixtures-gen shared-ops` writes the
# operations of. --require-only loads the editor's library and does nothing
# else: the cost of starting the editor, for a measurement to subtract from the
# measurement of an edit.
#
# On success the last line of the output is <out.xlsx> and the exit status is
# 0; an unknown editor or a wrong number of arguments aborts (non-zero).

EDITORS = {
  "rubyxl" => {
    # change_contents is one of rubyXL's convenience methods, which `require "rubyXL"`
    # does not load.
    load: lambda do
      require "rubyXL"
      require "rubyXL/convenience_methods"
    end,
    edit: lambda do |rows, input, out|
      workbook = RubyXL::Parser.parse(input)
      # The row index is 0-based: the sheet's row rows / 2 + 1 is index rows / 2.
      workbook["Data"][rows / 2][0].change_contents(-1)
      workbook.write(out)
    end
  }
}.freeze

USAGE = "usage: edit.rb <editor> <rows> <in.xlsx> <out.xlsx>|--require-only"

editor, rows, input, out = ARGV
abort USAGE if editor.nil? || rows.nil?

spec = EDITORS.fetch(editor) { abort "unknown editor #{editor.inspect}" }
spec.fetch(:load).call
unless rows == "--require-only"
  abort USAGE if input.nil? || out.nil? || ARGV.length != 4
  abort "rows must be a positive integer, not #{rows.inspect}" unless rows.match?(/\A[1-9][0-9]*\z/)

  spec.fetch(:edit).call(rows.to_i, input, out)
  puts out
end
