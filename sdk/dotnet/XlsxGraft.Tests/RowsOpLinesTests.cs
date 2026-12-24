// Splitting the rows of a row method into op lines.

using System.Text;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class RowsOpLinesTests
{
    private const string Head = "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[";

    [Fact]
    public void Gives_one_line_for_rows_that_fit_with_the_keys_in_order()
    {
        var lines = Lines(
            "appendRows",
            [new object?[] { "a", 1 }, new WriteRow([null], Number: 5), new JsonArray(2)],
            columns: [new JsonObject { ["type"] = "string", ["number_format"] = "0" }]);

        Assert.Equal(
            [
                ("{\"op\":\"appendRows\",\"sheet\":\"S\",\"columns\":[{\"type\":\"string\",\"numberFormat\":\"0\"}],"
                    + "\"rows\":[{\"cells\":[\"a\",1]},{\"row\":5,\"cells\":[null]},{\"cells\":[2]}]}", 0),
            ],
            lines);
    }

    [Fact]
    public void Gives_one_line_without_rows_for_empty_rows_and_keeps_empty_columns()
    {
        Assert.Equal(
            [("{\"op\":\"replaceRows\",\"sheet\":\"S\",\"columns\":[],\"rows\":[]}", 0)],
            Lines("replaceRows", [], columns: []));
    }

    [Fact]
    public void Gives_null_rows_as_the_value_of_rows_and_a_null_sheet_as_null()
    {
        Assert.Equal(
            [("{\"op\":\"rows\",\"sheet\":null,\"rows\":null}", 0)],
            RowsOpLines.Lines("rows", null!, null, null, 65_536).Select(Text));
    }

    [Fact]
    public void Closes_a_line_before_the_row_that_would_take_it_past_the_limit()
    {
        // A line of two rows is 62 bytes, one of three rows is 76.
        Assert.Equal(
            [
                (Head + "{\"cells\":[1]},{\"cells\":[2]}]}", 0),
                (Head + "{\"cells\":[3]},{\"cells\":[4]}]}", 2),
                (Head + "{\"cells\":[5]}]}", 4),
            ],
            Lines("rows", Numbers(1, 5), limit: 75));
    }

    [Fact]
    public void Keeps_a_line_of_exactly_the_limit_and_splits_at_one_byte_less()
    {
        Assert.Equal([0, 2], FirstItems(Numbers(1, 3), limit: 62));
        Assert.Equal([0, 1, 2], FirstItems(Numbers(1, 3), limit: 61));
    }

    [Fact]
    public void Counts_the_limit_in_bytes_not_characters()
    {
        // A line of one row of "あ" (3 bytes) is 52 bytes, one of two rows 70.
        object?[] rows = [new object?[] { "あ" }, new object?[] { "あ" }];

        Assert.Equal([0, 1], FirstItems(rows, limit: 69));
        Assert.Equal([0], FirstItems(rows, limit: 70));
    }

    [Fact]
    public void Gives_a_row_larger_than_the_limit_a_line_of_its_own_and_no_line_without_rows_before_it()
    {
        var long40 = new string('x', 40);
        var large = Head + "{\"cells\":[\"" + long40 + "\"]}]}";

        Assert.Equal(
            [(large, 0), (Head + "{\"cells\":[1]}]}", 1), (large, 2), (Head + "{\"cells\":[2]}]}", 3)],
            Lines("rows", [new object?[] { long40 }, new object?[] { 1 }, new object?[] { long40 }, new object?[] { 2 }], limit: 60));
    }

    [Fact]
    public void Reads_nothing_until_a_line_is_asked_for_then_one_row_past_the_line_and_disposes_when_the_caller_stops()
    {
        var rows = new Counted<object?>(Numbers(0, 1000));
        var columns = new Counted<JsonObject>([]);
        var lines = RowsOpLines.Lines("rows", "S", rows, columns, 62);
        Assert.Equal((0, 0), (rows.Enumerations, columns.Enumerations));

        using (var line = lines.GetEnumerator())
        {
            Assert.True(line.MoveNext());
            Assert.Equal((Head[..^8] + "\"columns\":[],\"rows\":[{\"cells\":[0]}]}", 0), Text(line.Current));
            Assert.Equal((1, 2, 0), (rows.Enumerations, rows.Moves, rows.Disposals));
        }

        Assert.Equal((1, 2, 1), (rows.Enumerations, rows.Moves, rows.Disposals));
    }

    [Fact]
    public void Gives_the_lines_before_a_row_that_is_refused_then_throws_and_disposes()
    {
        var rows = new Counted<object?>([.. Numbers(1, 3), "ab"]);
        List<(string, int)> given = [];

        var error = Assert.Throws<ArgumentException>(() =>
        {
            foreach (var line in RowsOpLines.Lines("rows", "S", rows, null, 62))
            {
                given.Add(Text(line));
            }
        });

        Assert.Equal("a row is a System.String; a row is a sequence of cells, a JsonObject or a WriteRow", error.Message);
        Assert.Equal([(Head + "{\"cells\":[1]},{\"cells\":[2]}]}", 0)], given);
        Assert.Equal(1, rows.Disposals);
    }

    private static object?[] Numbers(int from, int count) =>
        [.. Enumerable.Range(from, count).Select(number => new object?[] { number })];

    private static (string Json, int FirstItem) Text((byte[] Json, int FirstItem) line) =>
        (Encoding.UTF8.GetString(line.Json), line.FirstItem);

    private static IEnumerable<(string Json, int FirstItem)> Lines(
        string op, IEnumerable<object?> rows, IEnumerable<JsonObject>? columns = null, int limit = 65_536) =>
        RowsOpLines.Lines(op, "S", rows, columns, limit).Select(Text);

    private static IEnumerable<int> FirstItems(IEnumerable<object?> rows, int limit) =>
        Lines("rows", rows, limit: limit).Select(line => line.FirstItem);
}
