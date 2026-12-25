// The errors that the reports (VerifyReport, ViewReport, WriteReport) make from what the engine
// returned.

package io.github.kengos.xlsxgraft;

final class ReportErrors {

  private ReportErrors() {}

  /**
   * The exception for {@code status}, XLSX_GRAFT_ERR_INVALID_ARG, which only a call this package
   * built wrongly gets.
   */
  static XlsxGraftException bug(int status) {
    return new XlsxGraftException(
        "the engine refused a call this package built (status "
            + status
            + "): a bug of the package");
  }

  /** The diagnostic for a result whose JSON could not be read. */
  static Diagnostic unreadable(Json.UnreadableException error) {
    return StatusDiagnostic.error(
        "diagnostics_unreadable", "the engine's result could not be read: " + error.getMessage());
  }
}
