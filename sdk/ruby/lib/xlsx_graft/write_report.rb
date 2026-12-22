# frozen_string_literal: true

require "json"

module XlsxGraft
  # Turns what a write session returned into a {Result}: the status of its
  # finish, the result's JSON `{"ok", "error", "diagnostics",
  # "carriedDiagnostics", "stylesPart", "sheets", ...}` and the workbook's
  # bytes {WriteHandle#finish} returned.
  #
  # @api private
  class WriteReport
    class << self
      # @param status [Integer]
      # @param json [String, nil] the result's JSON
      # @param workbook [String, nil] the workbook's bytes, for a session in
      #   memory that is ok
      # @param handle [#number_at] the {WriteHandle}, which says which call of
      #   the block wrote a line
      # @return [Result] successful when the engine's `ok` is true. Its value
      #   is a {WriteOutput}, whether `ok` is true or not; it is nil only when
      #   this gem failed to get a result (a status other than OK, or JSON it
      #   cannot read).
      # @raise [Error] for XLSX_GRAFT_ERR_INVALID_ARG, which only a call this
      #   gem built wrongly gets
      def call(status, json, workbook, handle)
        return parsed(json, workbook, handle) if status == StatusDiagnostic::OK
        raise Error, ReportErrors.bug(status) if status == StatusDiagnostic::INVALID_ARG

        Result.failure([], error: StatusDiagnostic.call(status))
      end

      private

      def parsed(json, workbook, handle)
        report = JSON.parse(json, freeze: true)
        diagnostics = records(report.fetch("diagnostics"))
        output = output(report, workbook, stop(diagnostics, handle))
        return Result.success(output, diagnostics:) if report.fetch("ok") == true

        Result.failure(diagnostics, error: ReportErrors.failure(report.fetch("error")),
                                    value: output)
      rescue JSON::ParserError, KeyError, TypeError, NoMethodError => e
        ReportErrors.unreadable("the engine's result could not be read: #{e.message}")
      end

      def output(report, workbook, stop)
        WriteOutput.new(
          workbook:, stop:,
          sheets: report.fetch("sheets").map { |record| sheet(record) }.freeze,
          styles_part: styles_part(report.fetch("stylesPart")),
          carried_diagnostics: records(report.fetch("carriedDiagnostics"))
        )
      end

      def sheet(record)
        WriteOutputSheet.new(
          name: record.fetch("name"), added: record.fetch("added"),
          first_row: record.fetch("firstRow"), last_row: record.fetch("lastRow"),
          rows_op: record.fetch("rowsOp")
        )
      end

      def styles_part(record)
        record && WriteOutputStylesPart.new(
          cell_formats: record.fetch("cellFormats"),
          cell_formats_added: record.fetch("cellFormatsAdded")
        )
      end

      def records(list)
        list.map { |record| EngineDiagnostics.diagnostic(record) }.freeze
      end

      # Where the engine stopped: the call of the block that wrote the line of
      # the first error, when the first diagnostic of severity `error` has a
      # `location.line` and WriteHandle#number_at returns the call of the block
      # that wrote that line.
      def stop(diagnostics, handle)
        line = diagnostics.find { |d| d.severity == "error" }&.location&.fetch("line", nil)
        call = line && handle.number_at(line)
        call && WriteOutputStop.new(call:, item: nil)
      end
    end
  end
end
