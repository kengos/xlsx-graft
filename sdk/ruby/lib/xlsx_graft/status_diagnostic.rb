# frozen_string_literal: true

module XlsxGraft
  # Turns a C ABI status other than XLSX_GRAFT_OK into a {Diagnostic}, for
  # a status the engine keeps no failure of: one with no book to keep it
  # (an open), or after which its diagnostics cannot be read (a panic).
  #
  # The statuses that refuse a sheet are named as `xlsx-graft read` names
  # them in its end line's `error.code`; the book's diagnostics say them in
  # full, naming the sheet. The others name the status codes of
  # engine/capi/include/xlsx_graft.h.
  class StatusDiagnostic
    OK = 0
    PANIC = 2
    IO = 3
    INVALID_ARG = 4
    WORKBOOK_UNREADABLE = 5
    SHEET_UNREADABLE = 9

    # A fault of an argument the caller gave a view; not one of {CODES}, as it
    # raises ArgumentError rather than making a diagnostic.
    REQUEST_INVALID = 11

    # The status of a write handle's send when the session has ended. Not a
    # failure of the call, so not one of {CODES}: why the session ended is in
    # the session's result.
    WRITE_ENDED = 12

    CODES = {
      1 => ["null_arg", "the engine was passed a null pointer"],
      PANIC => ["panic", "the engine panicked; the call did not complete"],
      IO => ["io", "the host failed to open, read or write a file"],
      INVALID_ARG => ["invalid_arg", "the engine was passed text that is not UTF-8"],
      WORKBOOK_UNREADABLE => ["workbook_unreadable",
                              "the workbook cannot be read; the diagnostics say why"],
      6 => ["sheet_not_found", "no such sheet"],
      7 => ["sheet_ambiguous", "more than one sheet has the name, letter case aside"],
      8 => ["sheet_not_worksheet", "the sheet is not a worksheet"],
      SHEET_UNREADABLE => ["sheet_unreadable", "the sheet cannot be read; the diagnostics say why"],
      10 => ["closed", "the rows' book was closed"]
    }.freeze

    # The args and location of a diagnostic the gem makes: it has neither.
    NONE = {}.freeze

    class << self
      # @param status [Integer] the status a C ABI function returned
      # @param message [String, nil] what to say in place of the status's own
      #   message, for one that knows more (why the host failed)
      # @param detail [String, nil] the whole of `message`, when it is cut
      # @return [Diagnostic]
      def call(status, message: nil, detail: nil)
        code, default = CODES.fetch(status) do
          ["unknown_status", "the engine returned status #{status}, which this gem does not know"]
        end
        of(code, message || default, detail:)
      end

      # {.call} for a status a call into the library returned: for
      # XLSX_GRAFT_ERR_IO it says why the host failed, read from `library` on
      # this thread, so call it right after that call.
      #
      # @param status [Integer]
      # @param library [Capi, WriteCall]
      # @return [Diagnostic]
      def from(status, library)
        return call(status) unless status == IO

        call(status, message: library.error_message, detail: library.error_detail)
      end

      # An "error" diagnostic of the gem's own, not from the engine's
      # diagnostics.
      #
      # @return [Diagnostic]
      def of(code, message, detail: nil)
        Diagnostic.new(code:, severity: "error", message:, args: NONE, location: NONE,
                       decided_by: nil, fix: nil, detail:)
      end

      # A diagnostic of the gem's own whose message quotes `texts`, which the
      # gem did not write: the block makes the sentence, of each {Quoted} for
      # `message` and of each whole for `detail`, which is nil when the two are
      # the same.
      #
      # @param texts [Array<String>] of any encoding
      # @yieldparam shown [Array<String>] the texts as the sentence has them
      # @return [Diagnostic]
      def quoting(code, *texts)
        message = yield(*texts.map { |text| Quoted.of(text) })
        whole = yield(*texts.map { |text| Quoted.whole(text) })
        of(code, message, detail: (whole unless whole == message))
      end
    end
  end
end
