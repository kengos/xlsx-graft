# frozen_string_literal: true

module XlsxGraft
  class WriteSession
    # The ops of the links and notes of one sheet, written on a
    # {WriteSession}. Each is a method of the session that writes one line and
    # returns nil.
    #
    # A method takes the values the op needs as positional arguments and the
    # keys the op may leave out as keywords; a keyword that is nil is not
    # sent. The keys of a keyword's Hash are sent as camelCase. The SDK does
    # not check the content of a value: the engine does, and ends the session
    # with an `op_invalid` or `op_refused` diagnostic for one it does not take.
    #
    # @api private
    module LinkOps
      # Adds a link to a cell or a range, or replaces the link of the same range.
      # A link that shares a cell with another and has not the same range is
      # refused when the workbook is saved (`hyperlink_overlap`). Give one of
      # `url`, `target` and `defined_name`. The op writes no text and no format:
      # give the cell those with the ops of the content.
      #
      # @param sheet [String] the sheet
      # @param range [String] the cell or the range, such as `"A1"` or `"A2:B2"`
      # @param url [String, nil] an `http://`, `https://` or `mailto:` address
      # @param target [Hash, nil] cells of the workbook:
      #   `{ sheet: "Data", range: "B2" }`, `range` `"A1"` when left out
      # @param defined_name [String, nil] a defined name of the workbook or of
      #   the sheet
      # @param tooltip [String, nil] what is shown when the pointer is over the
      #   link
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def hyperlink(sheet, range, url: nil, target: nil, defined_name: nil, tooltip: nil)
        op("hyperlink", { "sheet" => sheet, "range" => range },
           url:, target:, defined_name:, tooltip:)
      end

      # Adds a note to a cell, or replaces the note of the cell.
      #
      # @param sheet [String] the sheet
      # @param at [String] the cell, such as `"B2"`
      # @param text [String] the text, with `"\n"` for a line break
      # @param author [String, nil] who wrote it
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def note(sheet, at, text, author: nil)
        op("note", { "sheet" => sheet, "at" => at, "text" => text }, author:)
      end
    end
  end
end
