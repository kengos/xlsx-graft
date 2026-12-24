// Turns what a write session returned into a Result: the status of its finish,
// the result's JSON ({"ok", "error", "diagnostics", "sheets", "stylesPart",
// "carriedDiagnostics"}) and the workbook. The diagnostics are read with
// EngineDiagnostics.Of, as the diagnostics of a Book are. Stop is not a key of
// the JSON: it is computed from the line and the pointer of the first error
// diagnostic. A missing key, a value of the wrong type or a number that does
// not fit an int makes a diagnostics_unreadable failure.

using System.Globalization;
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
    /// <param name="firstItemAt">
    /// A function that returns which element of a row method's rows is the first
    /// row of a line, as <see cref="WriteHandle.FirstItemAt"/> does, or
    /// <see langword="null"/> for any other line.
    /// </param>
    /// <returns>
    /// A success when the engine's <c>ok</c> is true. A failure has a value
    /// too; the value is <see langword="null"/> only when there is no result
    /// JSON that can be read.
    /// </returns>
    /// <exception cref="XlsxGraftException">
    /// The engine refused a call this package built (<c>XLSX_GRAFT_ERR_INVALID_ARG</c>), which only a bug of the package causes.
    /// </exception>
    internal static Result<WriteOutput> Call(
        (int Status, byte[]? Json, byte[]? Workbook) finished, Func<int, int?> numberAt, Func<int, int?> firstItemAt)
    {
        if (finished.Status == StatusDiagnostic.Ok)
        {
            return Parsed(finished.Json!, finished.Workbook, numberAt, firstItemAt);
        }

        return finished.Status == StatusDiagnostic.InvalidArg
            ? throw ReportErrors.Bug(finished.Status)
            : Result<WriteOutput>.Failure([], StatusDiagnostic.For(finished.Status), value: null);
    }

    private static Result<WriteOutput> Parsed(byte[] json, byte[]? workbook, Func<int, int?> numberAt, Func<int, int?> firstItemAt)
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
                Stop(diagnostics, numberAt, firstItemAt));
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

    private static WriteOutputStop? Stop(IReadOnlyList<Diagnostic> diagnostics, Func<int, int?> numberAt, Func<int, int?> firstItemAt)
    {
        var error = diagnostics.FirstOrDefault(diagnostic => diagnostic.Severity == "error");
        if (error is null || !error.Location.TryGetProperty("line", out var property))
        {
            return null;
        }

        var line = property.GetInt32();
        return numberAt(line) is { } call ? new WriteOutputStop(call, Item(error.Location, firstItemAt(line))) : null;
    }

    // For the pointer "/rows/N" or one under it, N plus the number (from 0) of
    // the element of the call's rows that is the line's first row; null for any
    // other pointer and for a line of an op that holds no rows. N is read as
    // ASCII digits only, and a sum that does not fit an int is null.
    private static int? Item(JsonElement location, int? firstItem)
    {
        const string Prefix = "/rows/";
        if (firstItem is not { } first
            || !location.TryGetProperty("pointer", out var property)
            || property.GetString() is not { } pointer
            || !pointer.StartsWith(Prefix, StringComparison.Ordinal))
        {
            return null;
        }

        var rest = pointer.AsSpan(Prefix.Length);
        var end = rest.IndexOf('/');
        var digits = end < 0 ? rest : rest[..end];

        // int.TryParse also takes NUL characters after the digits, so the
        // characters are checked first.
        return !digits.ContainsAnyExceptInRange('0', '9')
            && int.TryParse(digits, CultureInfo.InvariantCulture, out var index)
            && index <= int.MaxValue - first
                ? first + index
                : null;
    }
}
