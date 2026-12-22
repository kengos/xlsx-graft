# frozen_string_literal: true

module XlsxGraft
  # The count of the cell formats (the `xf` elements of `cellXfs`) in the
  # styles part (`xl/styles.xml`) of the workbook a write session wrote, as
  # {WriteOutput#styles_part}. The numbers are those of the part, not of the
  # `style` ops: a style no op used adds nothing, and two styles that are the
  # same cell format add one.
  #
  # @!attribute [r] cell_formats
  #   @return [Integer] how many cell formats the part has (0 for a workbook
  #     with no styles part)
  # @!attribute [r] cell_formats_added
  #   @return [Integer] `cell_formats` less the number the workbook had before
  #     the session (for a created workbook, the built-in blank one)
  WriteOutputStylesPart = Data.define(:cell_formats, :cell_formats_added)
end
