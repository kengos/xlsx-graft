# frozen_string_literal: true

module XlsxGraft
  # Cells with a tag, for a row or a cell op that needs more than a plain value:
  # a text that looks like a number, a formula, a style on a value. Each function
  # returns a frozen Hash with Symbol keys in the order the tag, (for a formula:
  # `result`, `array`), `style`. A keyword that is nil leaves its key out; the
  # returned Hash has the tag's key even when its value is nil. No function checks
  # or converts its value: the engine checks it when the engine receives the op.
  #
  # `date`, `time`, `datetime`, `duration` and `error` take the text in the
  # engine's form ("2026-12-15", "13:45:30.250", "2026-12-15T13:45:30.250",
  # "36:00:00.000", "#N/A"). A Date or a Time given to one of them is not
  # converted, and the op method the Hash is given to (`book.cell`,
  # `book.rows`) raises ArgumentError for it.
  #
  # @example Cells with a tag
  #   XlsxGraft::Cell.string("007")                  # => {string: "007"}
  #   XlsxGraft::Cell.number(3, style: "Head")       # => {number: 3, style: "Head"}
  #   XlsxGraft::Cell.formula("SUM(B2:B9)", result: 6, style: "Head")
  #   # => {formula: "SUM(B2:B9)", result: 6, style: "Head"}
  #   XlsxGraft::Cell.value(nil)                     # => {value: nil}, an empty cell
  #
  # @example Three ways to write a date with the style "Day"
  #   # The cell op converts a Date given to it, with the style as a keyword:
  #   book.cell("Data", "A2", Date.new(2026, 12, 15), style: "Day")
  #   # A row takes the date as text in a Cell.date:
  #   date = Date.new(2026, 12, 15)
  #   book.rows("Data", [[XlsxGraft::Cell.date(date.iso8601, style: "Day")]])
  #   # A column of a rows op has the type and the style, and its rows hold
  #   # a Date or the text in the engine's form:
  #   book.rows("Data", [[Date.new(2026, 12, 15)]], columns: [{ type: "date", style: "Day" }])
  module Cell
    class << self
      # @param value [String] the text of a string cell, written as it is
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{string: value}` with `style:` when given, frozen
      def string(value, style: nil)
        tagged(:string, value, style)
      end

      # @param value [Numeric] the number
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{number: value}` with `style:` when given, frozen
      def number(value, style: nil)
        tagged(:number, value, style)
      end

      # @param value [true, false] the boolean
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{bool: value}` with `style:` when given, frozen
      def bool(value, style: nil)
        tagged(:bool, value, style)
      end

      # @param value [String] the date as text in the engine's form, such as
      #   "2026-12-15"; a Date is not converted
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{date: value}` with `style:` when given, frozen
      def date(value, style: nil)
        tagged(:date, value, style)
      end

      # @param value [String] the time of day as text in the engine's form, such
      #   as "13:45:30.250"; a TimeOfDay or a Time is not converted
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{time: value}` with `style:` when given, frozen
      def time(value, style: nil)
        tagged(:time, value, style)
      end

      # @param value [String] the date and time as text in the engine's form,
      #   such as "2026-12-15T13:45:30.250"; a Time is not converted
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{datetime: value}` with `style:` when given, frozen
      def datetime(value, style: nil)
        tagged(:datetime, value, style)
      end

      # @param value [String] the elapsed time as text in the engine's form,
      #   such as "36:00:00.000"; a Numeric of seconds is not converted
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{duration: value}` with `style:` when given, frozen
      def duration(value, style: nil)
        tagged(:duration, value, style)
      end

      # @param value [String] the error value's text, such as "#N/A"; an
      #   XlsxGraft::CellError is not converted
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{error: value}` with `style:` when given, frozen
      def error(value, style: nil)
        tagged(:error, value, style)
      end

      # @param value [Object] a value the engine takes as a cell's value; nil is
      #   an empty cell. The value is not converted either: a Date, a Time, an
      #   XlsxGraft::TimeOfDay or an XlsxGraft::CellError inside the Hash stays as it
      #   is, and the op method raises ArgumentError because JSON cannot write it. To
      #   write such a value, give it to the op method itself
      #   (`book.cell("Data", "A2", date, style: "Day")`) or use the function of the
      #   value's tag (`Cell.date(date.iso8601)`, `Cell.datetime`, `Cell.time`,
      #   `Cell.error`).
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{value: value}` with `style:` when given, frozen
      def value(value, style: nil)
        tagged(:value, value, style)
      end

      # @param text [String, nil] the formula without the leading "="
      # @param result [Object, nil] the formula's cached result
      # @param array [String, nil] the range an array formula fills, such as "A1:A3"
      # @param style [String, nil] the name of a declared style
      # @return [Hash] `{formula: text}` with `result:`, `array:` and `style:`
      #   when given, frozen
      def formula(text, result: nil, array: nil, style: nil)
        cell = { formula: text }
        cell[:result] = result unless result.nil?
        cell[:array] = array unless array.nil?
        cell[:style] = style unless style.nil?
        cell.freeze
      end

      private

      def tagged(tag, value, style)
        cell = { tag => value }
        cell[:style] = style unless style.nil?
        cell.freeze
      end
    end
  end
end
