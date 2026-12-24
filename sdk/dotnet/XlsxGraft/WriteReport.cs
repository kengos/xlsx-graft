// Turns what a write session returned into a Result: the status of its finish,
// the result's JSON ({"ok", "error", "diagnostics", "sheets", "stylesPart",
// "carriedDiagnostics"}) and the workbook. The diagnostics are read with
// EngineDiagnostics.Of, as the diagnostics of a Book are. Stop is not a key of
// the JSON: it is computed from the line of the first error diagnostic. A
// missing key, a value of the wrong type or a number that does not fit an int
// makes a diagnostics_unreadable failure.

using System.Text.Json;

namespace XlsxGraft;

internal static class WriteReport
{
    /// <summary>The result of the session whose finish returned <paramref name="finished"/>.</summary>
    /// <param name="finished">What <see cref="WriteHandle.Finish"/> returned.</param>
    /// <param name="numberAt">
    /// A function that returns the number of the call of <c>build</c>'s op
    /// methods for a line of the NDJSON, as <see cref="WriteHandle.NumberAt"/>
    /// does, or <see langword="null"/> when no call wrote the line (the
    /// <c>create</c>, <c>open</c> or <c>save</c> line, or a line outside the
    /// chunk the engine ended the session in).
    /// </param>
    /// <returns>
    /// A success when the engine's <c>ok</c> is true. A failure has a value
    /// too; the value is <see langword="null"/> only when there is no result
    /// JSON that can be read.
    /// </returns>
    /// <exception cref="XlsxGraftException">
    /// The engine refused a call this package built (<c>XLSX_GRAFT_ERR_INVALID_ARG</c>), which only a bug of the package causes.
    /// </exception>
    internal static Result<WriteOutput> Call((int Status, byte[]? Json, byte[]? Workbook) finished, Func<int, int?> numberAt)
    {
        if (finished.Status == StatusDiagnostic.Ok)
        {
            return Parsed(finished.Json!, finished.Workbook, numberAt);
        }

        return finished.Status == StatusDiagnostic.InvalidArg
            ? throw ReportErrors.Bug(finished.Status)
            : Result<WriteOutput>.Failure([], StatusDiagnostic.For(finished.Status), value: null);
    }

    private static Result<WriteOutput> Parsed(byte[] json, byte[]? workbook, Func<int, int?> numberAt)
    {
        try
        {
            // Bytes that are not UTF-8 are a JsonException too.
            using var document = JsonDocument.Parse(json);
            var report = document.RootElement;
            var diagnostics = report.GetProperty("diagnostics").EnumerateArray().Select(EngineDiagnostics.Of).ToList();
            var output = new WriteOutput(
                workbook,
                [.. report.GetProperty("sheets").EnumerateArray().Select(Sheet)],
                StylesPart(report.GetProperty("stylesPart")),
                [.. report.GetProperty("carriedDiagnostics").EnumerateArray().Select(EngineDiagnostics.Of)],
                Stop(diagnostics, numberAt));
            return report.GetProperty("ok").GetBoolean()
                ? Result<WriteOutput>.Ok(output, diagnostics)
                : Result<WriteOutput>.Failure(diagnostics, ReportErrors.Error(report.GetProperty("error")), output);
        }
        catch (Exception error) when (EngineDiagnostics.Unreadable(error) || error is FormatException)
        {
            return Result<WriteOutput>.Failure([], ReportErrors.Unreadable(error), value: null);
        }
    }

    private static WriteOutputSheet Sheet(JsonElement record) =>
        new(
            record.GetProperty("name").GetString() ?? throw new InvalidOperationException("`name` is null"),
            record.GetProperty("added").GetBoolean(),
            Number(record.GetProperty("firstRow")),
            Number(record.GetProperty("lastRow")),
            record.GetProperty("rowsOp").GetString());

    private static int? Number(JsonElement value) =>
        value.ValueKind == JsonValueKind.Null ? null : value.GetInt32();

    private static WriteOutputStylesPart? StylesPart(JsonElement record) =>
        record.ValueKind == JsonValueKind.Null
            ? null
            : new WriteOutputStylesPart(
                record.GetProperty("cellFormats").GetInt32(),
                record.GetProperty("cellFormatsAdded").GetInt32());

    // Item is null: no method of WriteSession takes rows.
    private static WriteOutputStop? Stop(IReadOnlyList<Diagnostic> diagnostics, Func<int, int?> numberAt)
    {
        var error = diagnostics.FirstOrDefault(diagnostic => diagnostic.Severity == "error");
        return error is not null && error.Location.TryGetProperty("line", out var line) && numberAt(line.GetInt32()) is { } call
            ? new WriteOutputStop(call, null)
            : null;
    }
}
