using System.Text;
using System.Text.Json;

namespace XlsxGraft.Tests;

public sealed class WriteReportTests
{
    private const string Warning =
        """{"code":"c","severity":"warn","message":"m","args":{},"location":{"line":2},"decidedBy":null,"fix":null}""";

    private static readonly byte[] Workbook = [1, 2];

    // The line numbers that WriteReport passed to numberAt.
    private readonly List<int> asked = [];

    [Fact]
    public void An_ok_result_succeeds_with_a_value_holding_the_workbook_and_every_key_of_the_result()
    {
        var result = Call(
            0,
            $$"""
            {"ok":true,"error":null,"diagnostics":[{{Warning}}],
            "sheets":[{"name":"New","added":true,"firstRow":1,"lastRow":3,"rowsOp":null},
                      {"name":"Data","added":false,"firstRow":4,"lastRow":5,"rowsOp":"appendRows"}],
            "stylesPart":{"cellFormats":3,"cellFormatsAdded":2},
            "carriedDiagnostics":[{"code":"d","severity":"error","message":"n","args":{},"location":{"line":9},"decidedBy":null,"fix":null}]}
            """,
            Workbook);

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Equal([Reported("c", "warn", "m", """{"line":2}""")], result.Diagnostics);
        Assert.Equal(
            new WriteOutput(
                [1, 2],
                [new WriteOutputSheet("New", true, 1, 3, null), new WriteOutputSheet("Data", false, 4, 5, "appendRows")],
                new WriteOutputStylesPart(3, 2),
                [Reported("d", "error", "n", """{"line":9}""")],
                null),
            result.Value);
        Assert.Empty(asked);
    }

    [Fact]
    public void An_ok_result_with_no_workbook_has_a_value_whose_workbook_is_null()
    {
        var result = Call(0, Json(ok: true, error: "null", diagnostics: ""), null);

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], null), result.Value);
    }

    [Fact]
    public void A_result_that_is_not_ok_has_the_stop_of_the_call_that_wrote_the_line_of_the_error_diagnostic()
    {
        var error = """{"code":"op_invalid","severity":"error","message":"m","args":{},"location":{"line":3},"decidedBy":null,"fix":null}""";

        var result = Call(0, Json(ok: false, error: "null", diagnostics: error), null, number: 1);

        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal([Reported("op_invalid", "error", "m", """{"line":3}""")], result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], new WriteOutputStop(1, null)), result.Value);
        Assert.Equal([3], asked);
    }

    [Fact]
    public void Stop_is_read_from_the_first_error_diagnostic_and_not_from_a_warning_before_it_or_an_error_after_it()
    {
        var errors = """
            {"code":"op_refused","severity":"error","message":"m","args":{},"location":{"line":4},"decidedBy":null,"fix":null},
            {"code":"op_refused","severity":"error","message":"o","args":{},"location":{"line":5},"decidedBy":null,"fix":null}
            """;

        var result = Call(0, Json(ok: false, error: "null", diagnostics: $"{Warning},{errors}"), null, number: 2);

        Assert.Equal(new WriteOutput(null, [], null, [], new WriteOutputStop(2, null)), result.Value);
        Assert.Equal([4], asked);
    }

    [Fact]
    public void Stop_is_null_and_numberAt_is_not_called_for_an_error_diagnostic_with_no_line()
    {
        var error = """{"code":"op_invalid","severity":"error","message":"m","args":{},"location":{},"decidedBy":null,"fix":null}""";

        var result = Call(0, Json(ok: false, error: "null", diagnostics: error), null, number: 1);

        Assert.Equal(new WriteOutput(null, [], null, [], null), result.Value);
        Assert.Empty(asked);
    }

    [Fact]
    public void Stop_is_null_for_a_line_that_no_call_wrote()
    {
        var error = """{"code":"op_invalid","severity":"error","message":"m","args":{},"location":{"line":1},"decidedBy":null,"fix":null}""";

        var result = Call(0, Json(ok: false, error: "null", diagnostics: error), null, number: null);

        Assert.Equal(new WriteOutput(null, [], null, [], null), result.Value);
        Assert.Equal([1], asked);
    }

    [Fact]
    public void A_result_that_is_not_ok_fails_with_its_error_and_a_value_with_no_workbook_sheets_styles_part_or_stop()
    {
        var result = Call(0, Json(ok: false, error: """{"code":"io","message":"gone","detail":null}""", diagnostics: ""), null);

        Assert.False(result.Success);
        Assert.Equal(new Diagnostic("io", "error", "gone"), result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], null), result.Value);
    }

    [Fact]
    public void A_status_that_is_not_OK_fails_with_no_value()
    {
        var result = Call(2, null, null);

        Assert.False(result.Success);
        Assert.Equal(new Diagnostic("panic", "error", "the engine panicked; the call did not complete"), result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Null(result.Value);
    }

    [Theory]
    [InlineData("not json")]
    [InlineData("{}")]
    [InlineData("""{"ok":true,"error":null,"diagnostics":[],"stylesPart":null,"carriedDiagnostics":[]}""")]
    [InlineData("""{"ok":null,"error":null,"diagnostics":[],"sheets":[],"stylesPart":null,"carriedDiagnostics":[]}""")]
    [InlineData("""{"ok":true,"error":null,"diagnostics":[],"sheets":[{"name":null,"added":true,"firstRow":null,"lastRow":null,"rowsOp":null}],"stylesPart":null,"carriedDiagnostics":[]}""")]
    [InlineData("""{"ok":true,"error":null,"diagnostics":[],"sheets":[{"name":"S","added":true,"firstRow":2147483648,"lastRow":null,"rowsOp":null}],"stylesPart":null,"carriedDiagnostics":[]}""")]
    [InlineData("""{"ok":false,"error":null,"diagnostics":[{"code":"c","severity":"error","message":"m","args":{},"location":{"line":"x"},"decidedBy":null,"fix":null}],"sheets":[],"stylesPart":null,"carriedDiagnostics":[]}""")]
    public void JSON_that_cannot_be_read_fails_with_diagnostics_unreadable_and_no_value(string json)
    {
        var result = Call(0, json, Workbook);

        Assert.False(result.Success);
        var error = result.Error!;
        // The rest of the message is the JSON reader's, so only the prefix is compared.
        const string Prefix = "the engine's result could not be read: ";
        Assert.Equal(
            new Diagnostic("diagnostics_unreadable", "error", Prefix),
            error with { Message = error.Message[..Prefix.Length] });
        Assert.Empty(result.Diagnostics);
        Assert.Null(result.Value);
    }

    [Fact]
    public void An_invalid_arg_throws_XlsxGraftException()
    {
        var error = Assert.Throws<XlsxGraftException>(() => Call(4, null, null));

        Assert.Equal("the engine refused a call this package built (status 4): a bug of the package", error.Message);
    }

    [Theory]
    [InlineData("/rows/3/cells/0", 100, 103)]
    [InlineData("/rows/3", 100, 103)]
    [InlineData("/rows/0", 0, 0)]
    [InlineData("/rows/2147483647", 0, 2147483647)]
    [InlineData("/rows/2147483647", 1, null)]
    [InlineData("/rows/2147483648", 0, null)]
    [InlineData("/rows", 100, null)]
    [InlineData("/rows/", 100, null)]
    [InlineData("/rowsX/1", 100, null)]
    [InlineData("/rows/\u0663", 100, null)]
    [InlineData("/rows/3x", 100, null)]
    [InlineData("/rows/3\u0000", 100, null)]
    [InlineData("/rows/-1", 100, null)]
    [InlineData("/rows/ 1", 100, null)]
    [InlineData("/columns/0", 100, null)]
    [InlineData("/rows/3", null, null)]
    public void The_item_of_stop_is_the_first_element_of_the_line_plus_the_number_of_a_rows_pointer(string at, int? firstItem, int? item)
    {
        var location = $$"""{"line":3,"pointer":{{JsonSerializer.Serialize(at)}}}""";

        var result = Call(0, Stopped(location), null, number: 1, firstItem: firstItem);

        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal([Reported("op_invalid", "error", "m", location)], result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], new WriteOutputStop(1, item)), result.Value);
    }

    [Fact]
    public void The_item_of_stop_is_null_for_a_diagnostic_with_no_pointer()
    {
        var result = Call(0, Stopped("""{"line":3}"""), null, number: 1, firstItem: 100);

        Assert.Equal(new WriteOutput(null, [], null, [], new WriteOutputStop(1, null)), result.Value);
    }

    // A result's JSON whose one diagnostic is an error at `location`.
    private static string Stopped(string location) =>
        Json(
            ok: false,
            error: "null",
            diagnostics: $$"""{"code":"op_invalid","severity":"error","message":"m","args":{},"location":{{location}},"decidedBy":null,"fix":null}""");

    // A result's JSON with no sheet, styles part or carried diagnostic.
    private static string Json(bool ok, string error, string diagnostics) =>
        $$"""
        {"ok":{{(ok ? "true" : "false")}},"error":{{error}},"diagnostics":[{{diagnostics}}],
        "sheets":[],"stylesPart":null,"carriedDiagnostics":[]}
        """;

    private static Diagnostic Reported(string code, string severity, string message, string location) =>
        new(code, severity, message) { Location = JsonElement.Parse(location) };

    // `number` is what numberAt returns, and `firstItem` what firstItemAt returns.
    private Result<WriteOutput> Call(int status, string? json, byte[]? workbook, int? number = 0, int? firstItem = null) =>
        WriteReport.Call(
            (status, json is null ? null : Encoding.UTF8.GetBytes(json), workbook),
            line =>
            {
                asked.Add(line);
                return number;
            },
            _ => firstItem);
}
