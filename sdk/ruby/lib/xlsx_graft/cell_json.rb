# frozen_string_literal: true

require "date"

module XlsxGraft
  # Turns the Ruby value of one cell, of a row or of a cell op, into a value
  # JSON can write, as the engine takes it.
  #
  # | Ruby                                      | JSON value                       |
  # | ----------------------------------------- | -------------------------------- |
  # | nil, String, Integer, Float, true, false  | the value as it is               |
  # | Time                                      | `{"datetime" => "2026-12-15T09:05:07.250"}` |
  # | Date                                      | `{"date" => "2026-12-15"}`       |
  # | {TimeOfDay}                               | `{"time" => "07:05:03.009"}`     |
  # | {CellError}                               | `{"error" => "#N/A"}`            |
  # | Hash                                      | the Hash with its keys as camelCase Strings |
  #
  # A Time is written as its own wall-clock time, not converted to UTC, and
  # truncated to milliseconds. In a Hash, the keys of the Hash and of every Hash
  # inside it, in an Array or not, become camelCase Strings; the values are
  # otherwise left as they are (a Date inside a Hash is not converted). A value's
  # content is not checked: the engine checks the content when it receives the op.
  #
  # @api private
  class CellJson
    class << self
      # @param value [Object] the cell's value
      # @return [Object] the value to write as JSON
      # @raise [ArgumentError] for a value of a class the table in the class comment does not list;
      #   a DateTime is refused although it is a Date
      def call(value)
        case value
        when nil, String, Integer, Float, true, false then value
        when Time then { "datetime" => value.strftime("%Y-%m-%dT%H:%M:%S.%L") }
        when Date then { "date" => date(value) }
        when TimeOfDay then { "time" => time_of_day(value) }
        when CellError then { "error" => value.text }
        when Hash then Verifier::Policy.camelized(value)
        else raise ArgumentError, refusal(value)
        end
      end

      private

      # A DateTime is a Date, but the date tag has no time of day, so the time of a
      # DateTime would be lost; a DateTime is refused.
      def date(value)
        raise ArgumentError, refusal(value) if value.is_a?(DateTime)

        value.strftime("%Y-%m-%d")
      end

      def time_of_day(value)
        format("%<hour>02d:%<minute>02d:%<second>02d.%<millisecond>03d", **value.to_h)
      end

      def refusal(value)
        "a cell is nil, a String, an Integer, a Float, true, false, a Date, a Time, " \
          "an XlsxGraft::TimeOfDay, an XlsxGraft::CellError or a Hash, not #{value.class}"
      end
    end
  end
end
