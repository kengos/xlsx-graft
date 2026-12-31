# frozen_string_literal: true

module XlsxGraft
  # The errors the reports ({VerifyReport}, {ViewReport}, {WriteReport},
  # {EngineDiagnostics}) make from what the engine returned.
  #
  # @api private
  module ReportErrors
    class << self
      # @param status [Integer] the status the engine refused a call with
      # @return [String] the message of the {Error} for a call this gem built
      #   wrongly
      def bug(status)
        "the engine refused a call this gem built (status #{status}): a bug of the gem"
      end

      # @param error [Hash, nil] the `error` of an engine's JSON: a result's,
      #   or a book's diagnostics'
      # @return [Diagnostic, nil] nil when the engine gave no error
      def failure(error)
        error && StatusDiagnostic.of(error.fetch("code"), error.fetch("message"),
                                     detail: error.fetch("detail"))
      end

      # @param reason [String] why the engine's result could not be read,
      #   which may quote the result, and so the workbook
      # @return [Result] a failure whose error is `diagnostics_unreadable`,
      #   with no value and no detail
      def unreadable(reason)
        message = "the engine's result could not be read: #{Quoted.of(reason)}"
        Result.failure([], error: StatusDiagnostic.of("diagnostics_unreadable", message))
      end
    end
  end
end
