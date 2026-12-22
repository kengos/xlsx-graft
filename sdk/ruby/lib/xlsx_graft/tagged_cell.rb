# frozen_string_literal: true

module XlsxGraft
  # The tagged cell a cell op takes: always a Hash, so that the cell op can
  # merge the Hash into the keys of the cell op's JSON (`op`, `sheet`, `at`). A
  # value that {CellJson} writes as something other than a Hash is wrapped as
  # `{"value" => value}`; a `style:` is added as `"style"`.
  #
  # @api private
  class TaggedCell
    class << self
      # @param value [Object] the cell's value, as {CellJson} takes it
      # @param style [String, nil] the name of a declared style
      # @return [Hash{String => Object}]
      # @raise [ArgumentError] when the value is a Hash with a `style` key, nil
      #   included, and `style:` is given too, or for a value {CellJson.call} refuses
      def call(value, style: nil)
        cell = CellJson.call(value)
        cell = { "value" => cell } unless cell.is_a?(Hash)
        return cell if style.nil?

        if cell.key?("style")
          raise ArgumentError, "the cell has a style and style: is given too; give one of them"
        end

        cell.merge("style" => style)
      end
    end
  end
end
