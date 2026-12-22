# frozen_string_literal: true

module XlsxGraft
  # Turns what a write session returned into a {Result}: the status of its
  # finish, the result's JSON and the workbook the handle lent.
  #
  # @api private
  class WriteReport
    class << self
      # @param status [Integer]
      # @param json [String, nil] the result's JSON, as for {VerifyReport}
      # @param workbook [String, nil] the workbook's bytes, for a session in
      #   memory that is ok
      # @return [Result] as {VerifyReport.call} makes it, but with the
      #   workbook as its value
      # @raise [Error] for XLSX_GRAFT_ERR_INVALID_ARG, as {VerifyReport.call}
      def call(status, json, workbook)
        report = VerifyReport.call(status, json)
        return Result.success(workbook, diagnostics: report.diagnostics) if report.success?

        Result.failure(report.diagnostics, error: report.error, value: nil)
      end
    end
  end
end
