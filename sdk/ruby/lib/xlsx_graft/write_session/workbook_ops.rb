# frozen_string_literal: true

module XlsxGraft
  class WriteSession
    # The ops of the workbook as a whole, written on a {WriteSession}: its
    # sheets, its defined names and the styles a session declares. Each is a
    # method of the session that writes one line and returns nil.
    #
    # A method takes the values the op needs as positional arguments and the
    # keys the op may leave out as keywords; a keyword that is nil is not
    # sent, while a positional argument that is nil is sent as null. The keys
    # of a keyword's Hash, and of the Hashes inside it, are sent
    # as camelCase (`vertical_align:` as `verticalAlign`). The SDK does not
    # check the content of a value: the engine does, and ends the session with
    # an `op_invalid` or `op_refused` diagnostic for one it does not take.
    #
    # A Symbol value is written as its name by the json gem 2.10 or newer; the
    # json 2.9.1 that Ruby 3.4 ships refuses it, and the method raises
    # ArgumentError, as {WriteSession#raw_op} does.
    #
    # @api private
    module WorkbookOps
      # Adds a sheet.
      #
      # @param name [String] the sheet's name
      # @param position [Integer, nil] where the sheet goes, counted from 1; after
      #   the last sheet when nil
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def add_sheet(name, position: nil)
        op("addSheet", { "name" => name }, position:)
      end

      # Gives a sheet a new name; what the sheet holds is kept.
      #
      # @param sheet [String] the sheet to rename
      # @param name [String] the new name
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def rename_sheet(sheet, name)
        op("renameSheet", { "sheet" => sheet, "name" => name })
      end

      # Deletes a sheet.
      #
      # @param sheet [String] the sheet to delete
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def delete_sheet(sheet)
        op("deleteSheet", { "sheet" => sheet })
      end

      # Moves a sheet to a position.
      #
      # @param sheet [String] the sheet to move
      # @param position [Integer] the new position, counted from 1
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def move_sheet(sheet, position)
        op("moveSheet", { "sheet" => sheet, "position" => position })
      end

      # Makes a sheet visible, hidden or very hidden.
      #
      # @param sheet [String] the sheet
      # @param state [String] `"visible"`, `"hidden"` or `"veryHidden"`
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def set_sheet_state(sheet, state)
        op("setSheetState", { "sheet" => sheet, "state" => state })
      end

      # Makes a sheet the active sheet.
      #
      # @param sheet [String] the sheet
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def activate_sheet(sheet)
        op("activateSheet", { "sheet" => sheet })
      end

      # Sets a defined name to a formula, replacing the one of the same name
      # and scope.
      #
      # @param name [String] the defined name
      # @param formula [String] the formula, written without a leading `=`
      # @param scope [String, nil] the sheet the name is scoped to; the workbook
      #   when nil
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def set_defined_name(name, formula, scope: nil)
        op("setDefinedName", { "name" => name, "formula" => formula }, scope:)
      end

      # Removes a defined name.
      #
      # @param name [String] the defined name
      # @param scope [String, nil] the sheet the name is scoped to; the workbook
      #   when nil
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def remove_defined_name(name, scope: nil)
        op("removeDefinedName", { "name" => name }, scope:)
      end

      # Declares a style under a name, for the `style:` of a cell, a column or
      # a cell op to use. The groups are Hashes by the engine's keys, in
      # snake_case or camelCase (`{ bold: true, vertical_align: "superscript" }`).
      #
      # @param name [String] the style's name, declared once
      # @param font [Hash, nil] `name`, `size`, `bold`, `italic`, `strike`,
      #   `underline`, `color` and `vertical_align`
      # @param fill [Hash, nil] a pattern fill: `pattern`, `foreground` and
      #   `background`
      # @param border [Hash, nil] the edges `left`, `right`, `top`, `bottom` and
      #   `diagonal`, each a Hash of `style` and `color`, and `diagonal_up` and
      #   `diagonal_down`
      # @param number_format [String, nil] a number format code
      # @param alignment [Hash, nil] `horizontal`, `vertical`, `wrap_text`,
      #   `shrink_to_fit`, `indent` and `text_rotation`
      # @param protection [Hash, nil] `locked` and `hidden`
      # @return [nil]
      # @raise [ArgumentError] for a value JSON cannot write
      # @raise [ClosedError] once the block has ended
      def style(name, font: nil, fill: nil, border: nil, number_format: nil, alignment: nil,
                protection: nil)
        op("style", { "name" => name },
           font:, fill:, border:, number_format:, alignment:, protection:)
      end
    end
  end
end
