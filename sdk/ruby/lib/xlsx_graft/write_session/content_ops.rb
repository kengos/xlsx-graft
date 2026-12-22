# frozen_string_literal: true

module XlsxGraft
  class WriteSession
    # The ops that write the content of one sheet, written on a
    # {WriteSession}. Each is a method of the session that returns nil.
    #
    # A method takes the values the op needs as positional arguments and the
    # keys the op may leave out as keywords; a keyword that is nil is not
    # sent, while a positional argument that is nil is sent as null. The keys
    # of a keyword's Hash, and of the Hashes inside it, are sent as camelCase.
    # The SDK does not check the content of a value: the engine does, and ends
    # the session with an `op_invalid` or `op_refused` diagnostic for one it
    # does not take.
    #
    # A Symbol value is written as its name by the json gem 2.10 or newer; the
    # json 2.9.1 that Ruby 3.4 ships refuses it, and the method raises
    # ArgumentError, as {WriteSession#raw_op} does.
    #
    # @api private
    module ContentOps
      # The `value` a {#cell} call has when the caller leaves it out, which is
      # not the same as nil: nil empties the cell.
      OMITTED = Object.new.freeze
      private_constant :OMITTED

      # Writes rows to a sheet the session added.
      #
      # @param sheet [String] the sheet
      # @param rows [#to_a] the rows, each an Array of cells or a Hash
      #   (`{ row: 2, height: 30, cells: [...] }`); a cell is a value
      #   {CellJson} takes. The method calls `to_a` on it to get the Array of
      #   all the rows, so nil gives an op with no rows
      # @param columns [Array<Hash>, nil] the type and style of each column
      #   (`[{ type: "date", style: "Day" }]`)
      # @return [nil]
      # @raise [ArgumentError] for a cell {CellJson} refuses (a Symbol or a
      #   BigDecimal, for example) or a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def rows(sheet, rows, columns: nil)
        rows_op("rows", sheet, rows, columns)
      end

      # Writes rows after the last row of a sheet the workbook had.
      #
      # @param sheet [String] the sheet
      # @param rows [#to_a] as for {#rows}
      # @param columns [Array<Hash>, nil] as for {#rows}
      # @return [nil]
      # @raise [ArgumentError] for a cell {CellJson} refuses (a Symbol or a
      #   BigDecimal, for example) or a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def append_rows(sheet, rows, columns: nil)
        rows_op("appendRows", sheet, rows, columns)
      end

      # Writes rows in place of the rows of a sheet the workbook had.
      #
      # @param sheet [String] the sheet
      # @param rows [#to_a] as for {#rows}
      # @param columns [Array<Hash>, nil] as for {#rows}
      # @return [nil]
      # @raise [ArgumentError] for a cell {CellJson} refuses (a Symbol or a
      #   BigDecimal, for example) or a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def replace_rows(sheet, rows, columns: nil)
        rows_op("replaceRows", sheet, rows, columns)
      end

      # Writes one cell. Without a value, only the style is written; with a
      # value, the value and the style are written as {TaggedCell} makes them.
      #
      # @param sheet [String] the sheet
      # @param at [String] the cell reference, such as `"B3"`
      # @param value [Object] a value {CellJson} takes; nil empties the cell. Left
      #   out, the cell op writes the style alone
      # @param style [String, nil] the name of a declared style
      # @param replace_format [Boolean, nil] true gives the cell the format of
      #   `style` alone in place of its own
      # @return [nil]
      # @raise [ArgumentError] for a value {CellJson} refuses or JSON cannot
      #   write; when `value` is a Hash with a `style` key and `style:` is given
      #   too; when `value` is a Hash with an `op`, `sheet` or `at` key, which the
      #   cell op sets
      # @raise [ClosedError] once the block has ended
      def cell(sheet, at, value = OMITTED, style: nil, replace_format: nil)
        send_line do
          tagged = tagged_cell(value, style)
          reject_keys_of_the_op(tagged)
          { "op" => "cell", "sheet" => sheet, "at" => at, **tagged,
            **{ "replaceFormat" => replace_format }.compact }
        end
      end

      # Merges a range of cells.
      #
      # @param sheet [String] the sheet
      # @param range [String] a range of more than one cell, such as `"A1:B2"`
      # @param clear_values [Boolean, nil] true clears the values of the cells
      #   other than the top-left one
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def merge(sheet, range, clear_values: nil)
        op("merge", { "sheet" => sheet, "range" => range }, clear_values:)
      end

      # Removes the merge of a range of a sheet the workbook had.
      #
      # @param sheet [String] the sheet
      # @param range [String] the merged range, with the corners it was merged with
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def unmerge(sheet, range)
        op("unmerge", { "sheet" => sheet, "range" => range })
      end

      # Gives columns a width, or removes the width they have.
      #
      # @param sheet [String] the sheet
      # @param columns [String] a column or a range of columns, such as `"B"` or `"B:D"`
      # @param width [Numeric, nil] the width in characters; nil removes the
      #   width the columns have, and is sent as null
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def column_width(sheet, columns, width)
        op("columnWidth", { "sheet" => sheet, "columns" => columns, "width" => width })
      end

      # Gives a row of a sheet the workbook had a height, or removes the
      # height it has.
      #
      # @param sheet [String] the sheet
      # @param row [Integer] the row, counted from 1
      # @param height [Numeric, nil] the height in points; nil removes the
      #   height, and is sent as null
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def row_height(sheet, row, height)
        op("rowHeight", { "sheet" => sheet, "row" => row, "height" => height })
      end

      # Freezes the first rows and columns of a sheet.
      #
      # @param sheet [String] the sheet
      # @param rows [Integer, nil] how many rows to freeze; 0 when nil
      # @param columns [Integer, nil] how many columns to freeze; 0 when nil
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def freeze_panes(sheet, rows: nil, columns: nil)
        op("freezePanes", { "sheet" => sheet }, rows:, columns:)
      end

      # Protects a sheet.
      #
      # @param sheet [String] the sheet
      # @param password [String, nil] the password; the engine writes its hash.
      #   The sheet is protected without a password when nil
      # @param salt [String, nil] the salt of the hash, 16 bytes in base64
      # @param spin_count [Integer, nil] the spin count of the hash
      # @param allow [Hash, nil] what the protected sheet allows, each a boolean
      #   (`{ format_cells: true }`)
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def protect_sheet(sheet, password: nil, salt: nil, spin_count: nil, allow: nil)
        op("protectSheet", { "sheet" => sheet }, password:, salt:, spin_count:, allow:)
      end

      # Removes the protection of a sheet the workbook had.
      #
      # @param sheet [String] the sheet
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def unprotect_sheet(sheet)
        op("unprotectSheet", { "sheet" => sheet })
      end

      private

      # Writes all the rows as one line, whichever op it is.
      def rows_op(name, sheet, rows, columns)
        send_line do
          line = { "op" => name, "sheet" => sheet }
          line["columns"] = Verifier::Policy.camelized(columns) unless columns.nil?
          line.merge("rows" => rows.to_a.map { |row| row_json(row) })
        end
      end

      # An Array is the cells of a row; a Hash is a row, whose cells are
      # converted when they are an Array. A row that is neither an Array nor a
      # Hash is sent unconverted, and the engine refuses it with `not_object`.
      def row_json(row)
        case row
        when Array then { "cells" => row.map { |cell| CellJson.call(cell) } }
        when Hash then hash_row(Verifier::Policy.camelized(row))
        else row
        end
      end

      def hash_row(row)
        return row unless row["cells"].is_a?(Array)

        row.merge("cells" => row["cells"].map { |cell| CellJson.call(cell) })
      end

      # The cell's keys besides the op's: the style alone when the value is left out.
      def tagged_cell(value, style)
        return { "style" => style }.compact if value.equal?(OMITTED)

        TaggedCell.call(value, style:)
      end

      def reject_keys_of_the_op(tagged)
        key = %w[op sheet at].find { |name| tagged.key?(name) }
        return if key.nil?

        raise ArgumentError, "the cell has a key `#{key}` that the cell op sets"
      end
    end
  end
end
