// The row methods of WriteSession: the rows are read one at a time and sent as
// the lines of one or more ops.

using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class WriteSessionRowsTests
{
    private const string Create = "{\"op\":\"create\"}";
    private const string AddSheet1 = "{\"op\":\"addSheet\",\"name\":\"Sheet1\"}";
    private const string CellMessage =
        "a cell value is null, a string, a bool, an integer from sbyte to ulong, a double, a float, a DateOnly, a DateTime, a DateTimeOffset, a TimeOnly, a TimeSpan, a CellError or a JsonNode, not System.Object";

    private static readonly string Merged = VerifyCallTests.Fixture("merged.xlsx");

    private readonly SpyCall spy = new();
    private readonly Writer writer;

    public WriteSessionRowsTests()
    {
        writer = Writers.With(spy);
    }

    [Fact]
    public void Sends_100_000_rows_in_op_lines_of_at_most_65_536_bytes_with_the_op_sheet_and_columns_keys()
    {
        var rows = new Counted<object?>(Numbers(0, 100_000));

        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.Rows("Sheet1", rows, columns: [new JsonObject { ["type"] = "number" }]);
        });

        AssertAccepted(result, new WriteOutputSheet("Sheet1", true, 1, 100_000, null));
        var lines = OpLines("rows");
        const string Head = "{\"op\":\"rows\",\"sheet\":\"Sheet1\",\"columns\":[{\"type\":\"number\"}],\"rows\":[";
        Assert.Equal(28, lines.Length);
        Assert.Equal(65_536, lines.Max(Encoding.UTF8.GetByteCount));
        Assert.All(lines, line => Assert.StartsWith(Head, line, StringComparison.Ordinal));
        Assert.Equal(
            Enumerable.Range(0, 100_000),
            lines.SelectMany(Rows).Select(row => row.GetProperty("cells")[0].GetInt32()));
        var sizes = FirstCellsAndSizes(lines);
        Assert.Equal([(0, 3916), (3916, 3851), (7767, 3761)], sizes[..3]);
        Assert.Equal((98_816, 1184), sizes[^1]);
        Assert.Equal((1, 100_001, 1), (rows.Enumerations, rows.Moves, rows.Disposals));
    }

    [Theory]
    [InlineData(null)]
    [InlineData(1_000_000)]
    public void Numbers_rows_across_op_lines_the_same_with_no_policy_and_with_a_maxOpsLineBytes_larger_than_64_KiB(int? maximum)
    {
        var rows = Numbers(0, 10_000).ToList();
        rows[8000] = new JsonObject { ["row"] = 8001, ["cells"] = new JsonArray(8000) };
        var policy = maximum is null ? null : new JsonObject { ["maxOpsLineBytes"] = maximum };

        var result = Writers.With(spy, policy).CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.Rows("Sheet1", rows);
        });

        AssertAccepted(result, new WriteOutputSheet("Sheet1", true, 1, 10_000, null));
        var lines = OpLines("rows");
        Assert.Equal([(0, 3918), (3918, 3852), (7770, 2230)], FirstCellsAndSizes(lines));
        Assert.Contains("{\"row\":8001,\"cells\":[8000]}", lines[^1], StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("appendRows", 9, 10_008)]
    [InlineData("replaceRows", 1, 10_000)]
    public void Splits_the_rows_of_a_sheet_the_workbook_had(string op, int firstRow, int lastRow)
    {
        var result = writer.OpenBytes(File.ReadAllBytes(Merged), session => Call(session, op, "Sheet1", Numbers(0, 10_000)));

        AssertAccepted(result, new WriteOutputSheet("Sheet1", false, firstRow, lastRow, op), cellFormats: 4);
        Assert.Equal([(0, 3917), (3917, 3852), (7769, 2231)], FirstCellsAndSizes(OpLines(op)));
    }

    [Fact]
    public void Empty_rows_are_one_op_without_rows_which_removes_the_rows_of_the_sheet()
    {
        var result = writer.OpenBytes(File.ReadAllBytes(Merged), session => session.ReplaceRows("Sheet1", []));

        AssertAccepted(result, new WriteOutputSheet("Sheet1", false, null, null, "replaceRows"), cellFormats: 4);
        Assert.Equal(
            ["{\"op\":\"open\"}\n", "{\"op\":\"replaceRows\",\"sheet\":\"Sheet1\",\"rows\":[]}\n", "{\"op\":\"save\"}\n"],
            spy.Chunks);
    }

    [Fact]
    public void Rows_that_are_null_are_sent_as_the_value_of_rows()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.Rows("Sheet1", null!);
        });

        AssertStopped(result, "the op has a value that is not an array", ("wrong_type", "rows", "an array"), """{"line":3,"pointer":"/rows"}""");
        Assert.Equal([$"{Create}\n{AddSheet1}\n", "{\"op\":\"rows\",\"sheet\":\"Sheet1\",\"rows\":null}\n"], spy.Chunks);
    }

    [Fact]
    public void Reads_one_row_past_the_op_line_the_engine_stopped_at_and_gives_stop_item_0()
    {
        // The rows are bounded, so that a test that never stops reading ends.
        var rows = new Counted<object?>(Enumerable.Range(0, 1_000_000).Select(number => number == 0 ? Bogus() : Row(number)));

        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.Rows("Sheet1", rows);
        });

        AssertStopped(result, "the op has a key it does not take", ("unknown_key", "rows", ""), """{"line":3,"pointer":"/rows/0/cells/0"}""", item: 0);
        Assert.Equal((1, 3918, 1), (rows.Enumerations, rows.Moves, rows.Disposals));
        Assert.Equal([3917], OpLines("rows").Select(line => Rows(line).Count()));
    }

    [Fact]
    public void Says_which_element_the_engine_stopped_at_counted_over_all_the_op_lines()
    {
        var rows = Numbers(0, 6000).ToList();
        rows[5000] = Bogus();

        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.Rows("Sheet1", rows);
        });

        AssertStopped(result, "the op has a key it does not take", ("unknown_key", "rows", ""), """{"line":4,"pointer":"/rows/1082/cells/0"}""", item: 5000);
        Assert.Equal([(0, 3918), (3918, 2082)], FirstCellsAndSizes(OpLines("rows")));
    }

    [Fact]
    public void Does_not_read_rows_or_columns_given_after_a_held_op_the_engine_refuses()
    {
        var rows = new Counted<object?>(Numbers(0, 3));
        var columns = new Counted<JsonObject>([new JsonObject()]);

        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.RawOp(new JsonObject { ["op"] = "addSheet" });
            // The first call sends the held op and finds the session stopped;
            // the later calls find it stopped by an earlier call.
            session.Rows("Sheet1", rows, columns);
            session.AppendRows("Sheet1", rows, columns);
            session.ReplaceRows("Sheet1", rows, columns);
        });

        AssertStopped(result, "the op has no `name`", ("required", "addSheet", "name"), """{"line":3,"pointer":""}""");
        Assert.Equal((0, 0), (rows.Enumerations, columns.Enumerations));
        Assert.Equal([Create, AddSheet1, "{\"op\":\"addSheet\"}"], spy.Lines);
    }

    [Fact]
    public void Sends_each_op_line_when_complete_and_reads_one_row_past_the_line_stopped_at()
    {
        var rows = new Counted<object?>(Enumerable.Range(0, 300).Select(number => number == 150 ? Bogus() : Row(1)));

        var result = Writers.With(spy, new JsonObject { ["maxOpsLineBytes"] = 1000 }).CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.Rows("Sheet1", rows);
        });

        AssertStopped(result, "the op has a key it does not take", ("unknown_key", "rows", ""), """{"line":5,"pointer":"/rows/14/cells/0"}""", item: 150);
        var lines = OpLines("rows");
        Assert.Equal([68, 68, 67], lines.Select(line => Rows(line).Count()));
        Assert.All(lines, line => Assert.InRange(Encoding.UTF8.GetByteCount(line), 1, 1000));
        Assert.Equal((204, 1), (rows.Moves, rows.Disposals));
    }

    [Fact]
    public void Sends_a_row_larger_than_the_policys_limit_alone_and_reads_no_more()
    {
        var rows = new Counted<object?>(
        [
            .. Enumerable.Repeat(Row(1), 50),
            new object?[] { new string('x', 2000) },
            .. Enumerable.Repeat(Row(2), 5),
        ]);

        var result = Writers.With(spy, new JsonObject { ["maxOpsLineBytes"] = 1000 }).CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.Rows("Sheet1", rows);
        });

        AssertStopped(result, "the line is longer than the 1000 bytes an op may take", ("too_large", "", "1000"), """{"line":4}""");
        var lines = OpLines("rows");
        Assert.Equal([739, 2054], lines.Select(Encoding.UTF8.GetByteCount));
        Assert.Equal([50, 1], lines.Select(line => Rows(line).Count()));
        Assert.Equal((52, 1), (rows.Moves, rows.Disposals));
    }

    // The source of the rows fails: a cell that cannot be written, or MoveNext that throws.
    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void Has_sent_the_complete_op_lines_and_saves_nothing_when_the_error_leaves_build(bool badCell)
    {
        var rows = new Counted<object?>(Failing(badCell));

        var error = Assert.ThrowsAny<Exception>(() => writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.Rows("Sheet1", rows);
        }));

        AssertFailure(badCell, error);
        Assert.Equal(1, rows.Disposals);
        Assert.Equal(2, spy.Chunks.Count);
        Assert.Equal([$"{Create}\n{AddSheet1}\n"], spy.Chunks[..1]);
        Assert.Equal([(0, 3918)], FirstCellsAndSizes(OpLines("rows")));
        Assert.Equal(["close"], spy.Events);
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void Saves_the_complete_op_lines_and_no_later_row_when_build_catches_the_error(bool badCell)
    {
        var rows = new Counted<object?>(Failing(badCell));

        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            AssertFailure(badCell, Assert.ThrowsAny<Exception>(() => session.Rows("Sheet1", rows)));
        });

        AssertAccepted(result, new WriteOutputSheet("Sheet1", true, 1, 3918, null));
        Assert.Equal([(0, 3918)], FirstCellsAndSizes(OpLines("rows")));
        Assert.Equal(1, rows.Disposals);
    }

    [Theory]
    [InlineData("rows")]
    [InlineData("appendRows")]
    [InlineData("replaceRows")]
    public void Throws_ObjectDisposedException_without_reading_the_rows_after_build_returned(string op)
    {
        var rows = new Counted<object?>(Numbers(0, 3));
        WriteSession? kept = null;
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            kept = session;
        });

        Assert.Throws<ObjectDisposedException>(() => Call(kept!, op, "Sheet1", rows));

        AssertAccepted(result, new WriteOutputSheet("Sheet1", true, null, null, null));
        Assert.Equal(0, rows.Enumerations);
    }

    [Fact]
    public void Sends_the_ops_after_a_call_with_a_value_JSON_cannot_write()
    {
        var result = writer.CreateBytes(session =>
        {
            Assert.Throws<ArgumentException>(() => session.Rows("Sheet1", [new object?[] { double.NaN }]));
            session.AddSheet("Two");
        });

        AssertAccepted(result, new WriteOutputSheet("Two", true, null, null, null));
        Assert.Equal([$"{Create}\n", "{\"op\":\"addSheet\",\"name\":\"Two\"}\n{\"op\":\"save\"}\n"], spy.Chunks);
    }

    [Fact]
    public void Counts_a_row_method_call_that_threw_before_it_sent_a_line()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            Assert.Throws<ArgumentException>(() => session.Rows("Sheet1", ["ab"]));
            session.RawOp(new JsonObject { ["op"] = "addSheet" });
        });

        AssertStopped(result, "the op has no `name`", ("required", "addSheet", "name"), """{"line":3,"pointer":""}""", call: 2);
        Assert.Equal([Create, AddSheet1, "{\"op\":\"addSheet\"}", "{\"op\":\"save\"}"], spy.Lines);
    }

    [Fact]
    public void Gives_no_stop_item_for_a_call_that_is_not_a_row_method()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            var cells = new JsonArray(new JsonObject { ["bogus"] = 1 });
            var rows = new JsonArray(new JsonObject { ["cells"] = cells });
            session.RawOp(new JsonObject { ["op"] = "rows", ["sheet"] = "Sheet1", ["rows"] = rows });
        });

        AssertStopped(result, "the op has a key it does not take", ("unknown_key", "rows", ""), """{"line":3,"pointer":"/rows/0/cells/0"}""");
    }

    private static object? Row(int number) => new object?[] { number };

    // A row whose cell the engine refuses (unknown_key).
    private static object?[] Bogus() => new object?[] { new JsonObject { ["bogus"] = 1 } };

    private static IEnumerable<object?> Numbers(int from, int count) => Enumerable.Range(from, count).Select(Row);

    // 4,000 rows of which the row at index 3950 has a cell that cannot be
    // written; or 4,000 rows after which the source throws.
    private static IEnumerable<object?> Failing(bool badCell)
    {
        for (var number = 0; number < 4000; number++)
        {
            yield return badCell && number == 3950 ? new object?[] { new object() } : Row(number);
        }

        if (!badCell)
        {
            throw new InvalidOperationException("the source failed");
        }
    }

    private static void AssertFailure(bool badCell, Exception error)
    {
        Assert.Equal(badCell ? typeof(ArgumentException) : typeof(InvalidOperationException), error.GetType());
        Assert.Equal(badCell ? CellMessage : "the source failed", error.Message);
    }

    private static void Call(WriteSession session, string op, string sheet, IEnumerable<object?> rows)
    {
        Action<string, IEnumerable<object?>, IEnumerable<JsonObject>?> method = op switch
        {
            "rows" => session.Rows,
            "appendRows" => session.AppendRows,
            _ => session.ReplaceRows,
        };
        method(sheet, rows, null);
    }

    private static IEnumerable<JsonElement> Rows(string line) => JsonElement.Parse(line).GetProperty("rows").EnumerateArray();

    // For each op line: the first cell of its first row, and how many rows it holds.
    private static (int First, int Count)[] FirstCellsAndSizes(string[] lines) =>
        [.. lines.Select(line => (Rows(line).First().GetProperty("cells")[0].GetInt32(), Rows(line).Count()))];

    private static void AssertAccepted(Result<WriteOutput> result, WriteOutputSheet sheet, int cellFormats = 1)
    {
        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [sheet], new WriteOutputStylesPart(cellFormats, 0), [], null), result.Value! with { Workbook = null });
        Assert.Equal("PK"u8.ToArray(), result.Value!.Workbook![..2]);
    }

    // The engine stopped the session at `call`; 1 is the call after AddSheet.
    private static void AssertStopped(
        Result<WriteOutput> result,
        string message,
        (string Reason, string Op, string Hint) args,
        string location,
        int? item = null,
        int call = 1)
    {
        var expected = string.Create(CultureInfo.InvariantCulture, $$"""{"reason":"{{args.Reason}}","op":"{{args.Op}}","hint":"{{args.Hint}}"}""");
        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal(
            [new Diagnostic("op_invalid", "error", message) { Args = JsonElement.Parse(expected), Location = JsonElement.Parse(location) }],
            result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], new WriteOutputStop(call, item)), result.Value);
    }

    private string[] OpLines(string op) =>
        [.. spy.Lines.Where(line => line.StartsWith($"{{\"op\":\"{op}\"", StringComparison.Ordinal))];
}
