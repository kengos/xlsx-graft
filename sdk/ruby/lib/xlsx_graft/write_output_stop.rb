# frozen_string_literal: true

module XlsxGraft
  # Where the engine stopped a write session: {WriteOutput#stop}.
  #
  # The SDK adds it to the value of the result, not to the diagnostics; the
  # `location.line` of a diagnostic is the line of the NDJSON the SDK sent.
  #
  # @!attribute [r] call
  #   @return [Integer] which call of the block's op methods wrote the op the
  #     session stopped at, counted from 0 (`raw_op` included)
  # @!attribute [r] item
  #   @return [Object, nil] the element of the rows given to a row method that
  #     the session stopped at; nil until the SDK has row methods
  WriteOutputStop = Data.define(:call, :item)
end
