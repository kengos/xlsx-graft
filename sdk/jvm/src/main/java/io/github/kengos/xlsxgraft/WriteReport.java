// Turns what a write session returned into a Result. The result's JSON ({"ok", "error",
// "diagnostics", ...}) is read as a verify result's is. The value holds the workbook only: the
// result's sheets, stylesPart and carriedDiagnostics are not read, and stop is not computed (a
// later version of this package reads them and computes stop).

package io.github.kengos.xlsxgraft;

import java.util.Collections;

final class WriteReport {

  private WriteReport() {}

  /**
   * The result of a session whose handle was not made: {@code io} with the engine's {@code
   * message}, or as {@link #call} for another status. It has no value.
   *
   * @throws XlsxGraftException as {@link #call}
   */
  static Result<WriteOutput> notStarted(int status, String message) {
    if (status == StatusDiagnostic.IO) {
      return Result.failure(
          Collections.<Diagnostic>emptyList(), StatusDiagnostic.of(status, message));
    }
    return call(new WriteHandle.Finished(status, null, null, 0, Collections.<Integer>emptyList()));
  }

  /**
   * The result of the session whose finish returned {@code finished}. It is a success when the
   * engine's {@code ok} is true. A failure has a value too, with no workbook; the value is null
   * only when there is no result JSON that can be read.
   *
   * @throws XlsxGraftException the status is {@code XLSX_GRAFT_ERR_INVALID_ARG}, which only a call
   *     this package built wrongly gets
   */
  static Result<WriteOutput> call(WriteHandle.Finished finished) {
    Result<Void> report = VerifyReport.call(finished.status, finished.json);
    boolean unread =
        finished.status != StatusDiagnostic.OK
            || report.error() != null && "diagnostics_unreadable".equals(report.error().code());
    WriteOutput value =
        unread
            ? null
            : new WriteOutput(
                report.success() ? finished.workbook : null,
                Collections.<WriteOutputSheet>emptyList(),
                null,
                Collections.<Diagnostic>emptyList(),
                null);
    return report.success()
        ? Result.ok(value, report.diagnostics())
        : Result.failure(report.diagnostics(), report.error(), value);
  }
}
