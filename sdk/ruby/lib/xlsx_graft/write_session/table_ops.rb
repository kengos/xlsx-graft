# frozen_string_literal: true

module XlsxGraft
  class WriteSession
    # The ops of a table and of the filter of one sheet, written on a
    # {WriteSession}. Each is a method of the session that writes one line and
    # returns nil.
    #
    # A method takes the values the op needs as positional arguments and the
    # keys the op may leave out as keywords; a keyword that is nil is not
    # sent, while a positional argument that is nil is sent as null. The SDK
    # does not check the content of a value: the engine does, and ends the
    # session with an `op_invalid` or `op_refused` diagnostic for one it does
    # not take.
    #
    # @api private
    module TableOps
      # Gives a sheet the filter buttons of a range, or removes the filter it
      # has.
      #
      # @param sheet [String] the sheet
      # @param range [String, nil] the range from the row of the headers to the
      #   last row, such as `"A1:D10"`; nil removes the filter, and is sent as
      #   null
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def auto_filter(sheet, range)
        op("autoFilter", { "sheet" => sheet, "range" => range })
      end

      # Adds a table to a sheet: its header row, which the op writes, and the
      # rows below it, which other ops write. On a sheet the session added,
      # call it before the rows of the table.
      #
      # @param sheet [String] the sheet
      # @param name [String] the table's name, which formulas use
      # @param at [String] the top-left cell of the table, such as `"A1"`
      # @param columns [Array<String>] the names of the columns, from the left
      # @param last_row [Integer, nil] the last row of the table, at least the
      #   row below the header row; when nil, the table ends at the last row the
      #   sheet has when the workbook is saved, whatever its columns, and at
      #   least at the row below the header
      # @param table_style [String, nil] a table style built into Excel, or
      #   `"none"` for no style; `TableStyleMedium2` when nil
      # @param filter_buttons [Boolean, nil] false leaves the filter buttons off
      #   the header cells
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def add_table(sheet, name, at, columns, last_row: nil, table_style: nil,
                    filter_buttons: nil)
        op("addTable", { "sheet" => sheet, "name" => name, "at" => at, "columns" => columns },
           last_row:, table_style:, filter_buttons:)
      end
    end
  end
end
