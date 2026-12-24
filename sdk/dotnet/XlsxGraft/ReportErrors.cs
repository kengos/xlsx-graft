// The errors that the reports (VerifyReport, ViewReport, WriteReport) and
// Writer make from what the engine returned.

using System.Text.Json;

namespace XlsxGraft;

internal static class ReportErrors
{
    /// <summary>The exception for a call of this package that the engine refused as <c>XLSX_GRAFT_ERR_INVALID_ARG</c>.</summary>
    /// <param name="status">The status the C ABI call returned (<c>XLSX_GRAFT_ERR_INVALID_ARG</c>).</param>
    internal static XlsxGraftException Bug(int status) =>
        new($"the engine refused a call this package built (status {status}): a bug of the package");

    /// <summary>The <c>diagnostics_unreadable</c> diagnostic for a result's JSON that cannot be read.</summary>
    /// <param name="error">What reading the JSON threw.</param>
    internal static Diagnostic Unreadable(Exception error) =>
        StatusDiagnostic.Of("diagnostics_unreadable", $"the engine's result could not be read: {error.Message}");

    /// <summary>The diagnostic of a result's <c>error</c>, or <see langword="null"/> for a JSON null.</summary>
    /// <param name="error">The value of the result's <c>error</c> key.</param>
    /// <exception cref="Exception">One that <see cref="EngineDiagnostics.Unreadable"/> names, for JSON not of that shape.</exception>
    internal static Diagnostic? Error(JsonElement error) =>
        error.ValueKind == JsonValueKind.Null ? null : EngineDiagnostics.Failure(error);
}
