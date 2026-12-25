# frozen_string_literal: true

module XlsxGraft
  # The value of the {Result} of a write session. Its attributes are those of
  # the engine's write result (docs/sdk.md § "Writing in an SDK"), read into
  # Ruby types, and `stop`, which the SDK adds.
  #
  # It is the value of a failed result too. It is nil only when the SDK got no
  # result JSON from the engine that it could read: a status other than OK,
  # JSON it cannot read, or a session whose handle could not be made
  # (the block is then not called).
  #
  # When the result is not ok, the engine returns no workbook, no sheets and no
  # styles part: `workbook` is nil, `sheets` is empty and `styles_part` is nil.
  #
  # It has no `==`: compare its attributes.
  class WriteOutput
    # @return [String, nil] the bytes (BINARY) of the workbook a session in
    #   memory wrote, when its result is ok; nil for a session that wrote a
    #   file and for a result that is not ok
    attr_reader :workbook

    # @return [Array<WriteOutputSheet>] the sheets of the workbook written;
    #   empty when the result is not ok
    attr_reader :sheets

    # @return [WriteOutputStylesPart, nil] nil when the result is not ok, and
    #   when the styles part of a workbook written cannot be read to count its
    #   cell formats
    attr_reader :styles_part

    # @return [Array<Diagnostic>] the findings of the workbook written that the
    #   input workbook had too; empty when the workbook written was not
    #   verified
    attr_reader :carried_diagnostics

    # @return [WriteOutputStop, nil] set only when the engine stopped the
    #   session at the send of an op a call of the block wrote. nil when the
    #   session stopped at the `create`, `open` or `save` line, at a fault the
    #   engine finds when the session ends after the last chunk is sent (not at
    #   a send; the `location.line` of its diagnostic is the line of the op,
    #   which may be in any chunk), when the engine stopped the session for a
    #   fault whose diagnostic has no `location.line` (a part of the input
    #   workbook that cannot be read, or an `io` error), and when it did not
    #   stop.
    attr_reader :stop

    # @param workbook [String, nil]
    # @param sheets [Array<WriteOutputSheet>]
    # @param styles_part [WriteOutputStylesPart, nil]
    # @param carried_diagnostics [Array<Diagnostic>]
    # @param stop [WriteOutputStop, nil]
    def initialize(workbook:, sheets:, styles_part:, carried_diagnostics:, stop:)
      @workbook = workbook
      @sheets = sheets
      @styles_part = styles_part
      @carried_diagnostics = carried_diagnostics
      @stop = stop
      freeze
    end

    # Shows the workbook as its length in bytes only.
    #
    # @return [String]
    def inspect
      shown = workbook && "(#{workbook.bytesize} bytes)"
      "#<#{self.class.name} workbook=#{shown || "nil"}, sheets=#{sheets.inspect}, " \
        "styles_part=#{styles_part.inspect}, carried_diagnostics=#{carried_diagnostics.inspect}, " \
        "stop=#{stop.inspect}>"
    end
  end
end
