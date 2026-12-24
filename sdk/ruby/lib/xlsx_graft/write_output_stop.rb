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
  #   @return [Integer, nil] which element of the rows given to a row method the
  #     engine stopped the session at, counted from 0; nil when the stop is not
  #     at a row (the pointer of the diagnostic is neither `/rows/N` nor a pointer
  #     under it, or the op is not a row method)
  WriteOutputStop = Data.define(:call, :item)
end
