# frozen_string_literal: true

module XlsxGraft
  # How a message quotes text this gem did not write: on one line, without
  # control characters, and no longer than {LIMIT}.
  #
  # @api private
  module Quoted
    # How much of a text a message quotes, in characters.
    LIMIT = 200

    # The general category C (control, format, private-use, unassigned and
    # surrogate) and the line and paragraph separators.
    HIDDEN = /[\p{C}\p{Zl}\p{Zp}]+/
    private_constant :LIMIT, :HIDDEN

    class << self
      # @param text [#to_s] a String of any encoding
      # @return [String] UTF-8: `text` with each run of hidden characters as
      #   one space, then its start and `...` when that is longer than the
      #   limit. The cut is never through a character.
      def of(text)
        line = utf8(text.to_s).gsub(HIDDEN, " ")
        line.length > LIMIT ? "#{line[0, LIMIT]}..." : line
      end

      private

      # A BINARY text is read as UTF-8, one of another encoding is converted.
      # A text that cannot be read as characters either way keeps its
      # printable ASCII alone, each run of other bytes as one space.
      def utf8(text)
        read = if text.encoding == Encoding::BINARY
                 text.dup.force_encoding(Encoding::UTF_8)
               else
                 text.encode(Encoding::UTF_8)
               end
        read.valid_encoding? ? read : ascii(text)
      rescue EncodingError
        ascii(text)
      end

      def ascii(text)
        text.b.gsub(/[^\x20-\x7e]+/n, " ").force_encoding(Encoding::UTF_8)
      end
    end
  end
  private_constant :Quoted
end
