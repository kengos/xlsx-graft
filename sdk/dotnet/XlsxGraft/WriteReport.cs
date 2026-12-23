// Turns what a write session returned into a Result: the status of its finish,
// the result's JSON ({"ok", "error", "diagnostics", ...}), read as a verify
// result's is, and the workbook. The value holds the workbook only: the
// result's sheets, stylesPart and carriedDiagnostics are not read, and Stop is
// not computed (a later version of this package reads them and computes Stop).

namespace XlsxGraft;

internal static class WriteReport
{
    /// <summary>The result of the session whose finish returned <paramref name="finished"/>.</summary>
    /// <param name="finished">What <see cref="WriteHandle.Finish"/> returned.</param>
    /// <returns>
    /// A success when the engine's <c>ok</c> is true. A failure also has a
    /// value, whose <see cref="WriteOutput.Workbook"/> is <see langword="null"/>;
    /// the value is <see langword="null"/> only
    /// when there is no result JSON that can be read.
    /// </returns>
    /// <exception cref="XlsxGraftException">As for <see cref="VerifyReport.Call"/>.</exception>
    internal static Result<WriteOutput> Call((int Status, byte[]? Json, byte[]? Workbook) finished)
    {
        var report = VerifyReport.Call(finished.Status, finished.Json);
        var value = finished.Status != StatusDiagnostic.Ok || report.Error?.Code == "diagnostics_unreadable"
            ? null
            : new WriteOutput(report.Success ? finished.Workbook : null, [], null, [], null);
        return report.Success
            ? Result<WriteOutput>.Ok(value!, report.Diagnostics)
            : Result<WriteOutput>.Failure(report.Diagnostics, report.Error, value);
    }
}
