// The op methods addTable, autoFilter, hyperlink and note: the lines they send,
// what the engine writes for them and how it refuses them.

using System.IO.Compression;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class WriteSessionTableLinkTests
{
    private readonly SpyCall spy = new();
    private readonly Writer writer;

    public WriteSessionTableLinkTests()
    {
        writer = Writers.With(spy);
    }

    [Fact]
    public void The_table_and_link_op_methods_send_one_line_each()
    {
        writer.CreateBytes(session =>
        {
            session.AutoFilter("S", "A1:B4");
            session.AutoFilter("S", null);
            session.AddTable("S", "Sales", "A1", ["Item", "Amount"]);
            session.AddTable("S", "T", "A1", ["a"], lastRow: 4, tableStyle: "none", filterButtons: false);
            session.Hyperlink("S", "A1", url: "https://example.com/", tooltip: "t");
            session.Hyperlink("S", "A2:B2", target: new JsonObject { ["sheet"] = "My Data", ["range"] = "B2" });
            session.Hyperlink("S", "A3", definedName: "Total");
            session.Note("S", "B2", "a\nb", author: "Kim");
        });

        // The engine stops at the first op, as there is no sheet S; the lines are all held by then.
        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"autoFilter\",\"sheet\":\"S\",\"range\":\"A1:B4\"}",
                "{\"op\":\"autoFilter\",\"sheet\":\"S\",\"range\":null}",
                "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"Sales\",\"at\":\"A1\",\"columns\":[\"Item\",\"Amount\"]}",
                "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":[\"a\"],\"lastRow\":4,\"tableStyle\":\"none\",\"filterButtons\":false}",
                "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A1\",\"url\":\"https://example.com/\",\"tooltip\":\"t\"}",
                "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A2:B2\",\"target\":{\"sheet\":\"My Data\",\"range\":\"B2\"}}",
                "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A3\",\"definedName\":\"Total\"}",
                "{\"op\":\"note\",\"sheet\":\"S\",\"at\":\"B2\",\"text\":\"a\\nb\",\"author\":\"Kim\"}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
    }

    [Fact]
    public void The_table_and_link_op_methods_send_no_key_for_an_optional_argument_that_is_null()
    {
        writer.CreateBytes(session =>
        {
            session.AddTable("S", "T", "A1", ["a", null!], lastRow: null, tableStyle: null, filterButtons: null);
            session.AddTable("S", "T", "A1", null!);
            session.Hyperlink("S", "A1", url: null, target: null, definedName: null, tooltip: null);
            session.Note("S", "B2", "x", author: null);
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":[\"a\",null]}",
                "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":null}",
                "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A1\"}",
                "{\"op\":\"note\",\"sheet\":\"S\",\"at\":\"B2\",\"text\":\"x\"}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
    }

    [Fact]
    public void Empty_and_zero_values_and_every_destination_given_are_sent()
    {
        writer.CreateBytes(session =>
        {
            session.AddTable("S", "T", "A1", ["a"], lastRow: 0, tableStyle: "", filterButtons: false);
            session.Hyperlink("S", "A1", url: "", target: new JsonObject(), definedName: "", tooltip: "");
            session.Note("S", "A1", "a", author: "");
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":[\"a\"],\"lastRow\":0,\"tableStyle\":\"\",\"filterButtons\":false}",
                "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A1\",\"url\":\"\",\"target\":{},\"definedName\":\"\",\"tooltip\":\"\"}",
                "{\"op\":\"note\",\"sheet\":\"S\",\"at\":\"A1\",\"text\":\"a\",\"author\":\"\"}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
    }

    [Fact]
    public void A_null_for_every_required_argument_is_sent_as_null()
    {
        writer.CreateBytes(session =>
        {
            session.AddTable(null!, null!, null!, null!);
            session.Hyperlink(null!, null!);
            session.Note(null!, null!, null!);
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addTable\",\"sheet\":null,\"name\":null,\"at\":null,\"columns\":null}",
                "{\"op\":\"hyperlink\",\"sheet\":null,\"range\":null}",
                "{\"op\":\"note\",\"sheet\":null,\"at\":null,\"text\":null}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
    }

    [Fact]
    public void Hyperlink_sends_the_keys_of_the_target_in_camelCase()
    {
        var target = new JsonObject { ["a_b"] = 1 };

        writer.CreateBytes(session => session.Hyperlink("S", "A1", target: target));

        Assert.Equal("{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A1\",\"target\":{\"aB\":1}}", spy.Lines[1]);
        Assert.Equal("{\"a_b\":1}", target.ToJsonString());
    }

    [Fact]
    public void AddTable_throws_ArgumentException_for_a_column_UTF8_cannot_encode()
    {
        writer.CreateBytes(session => Assert.Throws<ArgumentException>(() => session.AddTable("S", "T", "A1", ["\uD800"])));

        Assert.Equal(["{\"op\":\"create\"}", "{\"op\":\"save\"}"], spy.Lines);
    }

    [Fact]
    public void A_call_of_AddTable_whose_columns_throw_is_counted()
    {
        var throwing = Enumerable.Range(0, 1).Select<int, string>(_ => throw new NotSupportedException());

        var result = writer.CreateBytes(session =>
        {
            Assert.Throws<NotSupportedException>(() => session.AddTable("S", "T", "A1", throwing));
            session.AddSheet("");
        });

        Assert.Equal(new WriteOutputStop(1, null), result.Value!.Stop);
    }

    [Fact]
    public void The_engine_writes_the_table_the_filter_the_links_and_the_note()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.AddSheet("My Data");
            session.SetDefinedName("Total", "'My Data'!$B$2");
            session.AddTable("S", "Sales", "A1", ["Item", "Amount"]);
            session.Rows("S", [new object?[] { "a", 1 }, new object?[] { "b", 2 }]);
            session.AutoFilter("S", "D1:E4");
            session.Hyperlink("S", "G1", url: "https://example.com/", tooltip: "tip");
            session.Hyperlink("S", "G2:H2", target: new JsonObject { ["sheet"] = "My Data", ["range"] = "B2" });
            session.Hyperlink("S", "G3", definedName: "Total");
            session.Note("S", "B2", "a\nb", author: "Kim");
        });

        Assert.Empty(result.Diagnostics);
        Assert.True(result.Success);
        var parts = Parts(result.Value!.Workbook!);
        var (name, sheet) = Assert.Single(parts, part => part.Value.Contains("<tableParts", StringComparison.Ordinal));
        var table = Assert.Single(parts, part => part.Key.StartsWith("xl/tables/", StringComparison.Ordinal)).Value;
        var comments = Assert.Single(parts, part => part.Key.StartsWith("xl/comments", StringComparison.Ordinal)).Value;
        Assert.Contains("name=\"Sales\"", table, StringComparison.Ordinal);
        Assert.Contains("ref=\"A1:B3\"", table, StringComparison.Ordinal);
        Assert.Contains("<author>Kim</author>", comments, StringComparison.Ordinal);
        Assert.Contains("ref=\"B2\"", comments, StringComparison.Ordinal);
        Assert.Contains("<autoFilter ref=\"D1:E4\"", sheet, StringComparison.Ordinal);
        Assert.Contains("<hyperlink ref=\"G1\"", sheet, StringComparison.Ordinal);
        Assert.Contains("<hyperlink ref=\"G2:H2\"", sheet, StringComparison.Ordinal);
        Assert.Contains("<hyperlink ref=\"G3\"", sheet, StringComparison.Ordinal);
        Assert.Contains("Target=\"https://example.com/\"", parts[name.Replace("worksheets/", "worksheets/_rels/", StringComparison.Ordinal) + ".rels"], StringComparison.Ordinal);

        var removed = writer.OpenBytes(result.Value.Workbook!, session => session.AutoFilter("S", null));

        Assert.True(removed.Success);
        Assert.DoesNotContain("<autoFilter", Parts(removed.Value!.Workbook!)[name], StringComparison.Ordinal);
    }

    [Fact]
    public void Hyperlink_without_a_destination_is_refused()
    {
        var result = WithSheet(session => session.Hyperlink("S", "A1"));

        AssertRefused("op_invalid", "{\"reason\":\"required\",\"op\":\"hyperlink\",\"hint\":\"url\"}", "{\"line\":3,\"pointer\":\"\"}", result);
    }

    [Fact]
    public void AddTable_without_a_column_is_refused()
    {
        var result = WithSheet(session => session.AddTable("S", "T", "A1", []));

        AssertRefused("op_invalid", "{\"reason\":\"out_of_range\",\"op\":\"addTable\",\"hint\":\"1 to 16384\"}", "{\"line\":3,\"pointer\":\"/columns\"}", result);
    }

    [Fact]
    public void AddTable_with_a_table_style_that_is_none_in_another_case_is_refused()
    {
        var result = WithSheet(session => session.AddTable("S", "T", "A1", ["a"], tableStyle: "None"));

        AssertRefused("op_invalid", "{\"reason\":\"unknown_value\",\"op\":\"addTable\",\"hint\":\"\"}", "{\"line\":3,\"pointer\":\"/tableStyle\"}", result);
    }

    private Result<WriteOutput> WithSheet(Action<WriteSession> op) => writer.CreateBytes(session =>
    {
        session.AddSheet("S");
        op(session);
    });

    private static void AssertRefused(string code, string args, string location, Result<WriteOutput> result)
    {
        Assert.False(result.Success);
        Assert.Null(result.Error);
        var diagnostic = Assert.Single(result.Diagnostics);
        Assert.Equal(code, diagnostic.Code);
        Assert.Equal(args, diagnostic.Args.ToString());
        Assert.Equal(location, diagnostic.Location.ToString());
        Assert.Equal(new WriteOutputStop(1, null), result.Value!.Stop);
    }

    private static Dictionary<string, string> Parts(byte[] workbook)
    {
        using var zip = new ZipArchive(new MemoryStream(workbook), ZipArchiveMode.Read);
        return zip.Entries.ToDictionary(entry => entry.FullName, entry =>
        {
            using var reader = new StreamReader(entry.Open());
            return reader.ReadToEnd();
        });
    }
}
