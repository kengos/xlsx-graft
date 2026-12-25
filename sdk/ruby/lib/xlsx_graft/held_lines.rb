# frozen_string_literal: true

module XlsxGraft
  # The op lines a {WriteHandle} sends to the engine in one chunk: their bytes
  # and, for each line, the number of the call that wrote it and, for a line of
  # an op that holds rows, which element of the call's rows its first row is.
  #
  # @api private
  class HeldLines
    # @return [String] the lines, each with a line break after it
    attr_reader :bytes

    def initialize
      @bytes = +""
      @numbers = []
      @first_items = []
    end

    # @param json [String] a line without a line break
    # @param number [Integer, nil] the number of the call that wrote it
    # @param first_item [Integer, nil] the number (from 0) of the element of the
    #   call's rows that is the line's first row
    def add(json, number, first_item)
      @bytes << json << "\n"
      @numbers << number
      @first_items << first_item
    end

    # @return [Integer] how many lines there are
    def count
      @numbers.size
    end

    # @param index [Integer] which line, from 0
    # @return [Integer, nil] the number of the call that wrote it; nil when no
    #   call did, and for an index that is not a line's
    def number_at(index)
      @numbers[index] unless index.negative?
    end

    # @param index [Integer] as for {#number_at}
    # @return [Integer, nil] the element that is the line's first row; nil for a
    #   line of an op that holds no rows, and for an index that is not a line's
    def first_item_at(index)
      @first_items[index] unless index.negative?
    end
  end
end
