# frozen_string_literal: true

require "json"

module XlsxGraft
  # Splits the rows of a `rows`, `appendRows` or `replaceRows` op into the
  # lines of several ops of the same name on the same sheet, so that the rows
  # are read one at a time and no line grows with the number of rows.
  #
  # Each line has the keys `op`, `sheet`, `columns` (when given) and `rows`, in
  # that order. A line is closed before the row that would make it longer than
  # the limit, so a line is at most the limit in bytes; a row that alone makes a
  # line longer than the limit is a line of its own, and the engine decides
  # whether it is too large. The engine numbers a row that leaves out
  # `row` after the last row of the op line before it, so splitting the rows
  # changes no row number.
  #
  # A row is converted as it is read: an Array is the cells of a row (each
  # converted by {CellJson}); a Hash is a row, whose keys become camelCase and
  # whose `cells`, when an Array, are converted; any other row is sent as it is,
  # and the engine refuses it with `not_object`.
  #
  # @api private
  class RowsOpLines
    private_class_method :new

    class << self
      # Yields the lines of the ops, one at a time. Once the block leaves
      # with `break`, no more rows are read; the one row that made the line
      # close has been read and is not sent.
      #
      # @param name [String] the op: `"rows"`, `"appendRows"` or `"replaceRows"`
      # @param sheet [String] the sheet
      # @param rows [#each, Object] the rows, read with `each`. An object without
      #   `each` (nil, a number) is sent as the value of `rows`, as one line
      # @param columns [Array<Hash>, nil] the columns, written with camelCase keys
      # @param limit [Integer] the most bytes a line may have, its line break
      #   not counted
      # @yieldparam json [String] a line of an op, without a line break; empty
      #   rows give one line with no rows
      # @yieldparam first_item [Integer] which element of `rows` the first row
      #   of the line is, from 0; 0 for a line that holds no row
      # @return [nil]
      # @raise [ArgumentError] for a cell {CellJson} refuses; the lines before
      #   it were yielded
      # @raise [JSON::GeneratorError, JSON::NestingError] for a value JSON
      #   cannot write
      def each(name, sheet, rows, columns, limit:, &)
        keys = { "op" => name, "sheet" => sheet }
        keys["columns"] = Verifier::Policy.camelized(columns) unless columns.nil?
        start = "#{JSON.generate(keys, strict: true).chop},\"rows\":"
        if rows.respond_to?(:each)
          new(start, rows, limit).each_line(&)
        else
          yield("#{start}#{JSON.generate(rows, strict: true)}}", 0)
        end
        nil
      end
    end

    # @param start [String] a line up to the `"rows":` that begins the Array of rows
    # @param rows [#each]
    # @param limit [Integer]
    def initialize(start, rows, limit)
      @head = "#{start}[".freeze
      @rows = rows
      @limit = limit
    end

    # @yieldparam json [String]
    # @yieldparam first_item [Integer]
    def each_line(&)
      @line = +@head
      @first = 0
      index = -1
      @rows.each { |row| take(JSON.generate(row_json(row), strict: true), index += 1, &) }
      yield(closed, @first)
    end

    private

    # Adds the row to the line, closing the line first when the row would make
    # it longer than the limit and the line holds a row.
    def take(json, index)
      if holds_a_row? && @line.bytesize + json.bytesize + 3 > @limit
        yield(closed, @first)
        @line = +@head
        @first = index
      end
      @line << "," if holds_a_row?
      @line << json
    end

    def holds_a_row?
      @line.bytesize > @head.bytesize
    end

    def closed
      @line << "]}"
    end

    # An Array is the cells of a row; a Hash is a row, whose cells are
    # converted when they are an Array. A row that is neither an Array nor a
    # Hash is sent unconverted.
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
  end
end
