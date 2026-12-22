# frozen_string_literal: true

module XlsxGraft
  # One sheet of the workbook a write session wrote, in the order of the
  # workbook, hidden sheets included. It is an entry of
  # {WriteOutput#sheets}, made from one object of the engine's `sheets`.
  #
  # `first_row` and `last_row` are the first and last row with a cell or a
  # height that the session wrote to the sheet, not the extent of the sheet.
  # For a sheet the session added they are the rows of the `rows` and `cell`
  # ops; for a sheet the workbook had, the rows of `appendRows` and
  # `replaceRows` ops. After `appendRows` the rows above `first_row` are still
  # in the sheet, and after `appendRows` or `replaceRows`, `last_row` is also
  # the last row of the sheet. Both are nil when the session wrote no row to
  # the sheet.
  #
  # `rows_op` is "appendRows" or "replaceRows" when one of those ops named a
  # sheet the workbook had (also when it wrote no row), and nil for every
  # other sheet. nil does not mean the sheet is unchanged.
  #
  # @!attribute [r] name
  #   @return [String]
  # @!attribute [r] added
  #   @return [Boolean] whether the session added the sheet
  # @!attribute [r] first_row
  #   @return [Integer, nil]
  # @!attribute [r] last_row
  #   @return [Integer, nil]
  # @!attribute [r] rows_op
  #   @return [String, nil] "appendRows", "replaceRows" or nil
  WriteOutputSheet = Data.define(:name, :added, :first_row, :last_row, :rows_op)
end
