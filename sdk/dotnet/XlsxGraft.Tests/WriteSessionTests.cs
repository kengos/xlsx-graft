using System.Collections;
using System.Collections.ObjectModel;
using System.Dynamic;
using System.Globalization;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class WriteSessionTests
{
    private const string Salt = "AAAAAAAAAAAAAAAAAAAAAA==";

    private static readonly string Merged = VerifyCallTests.Fixture("merged.xlsx");

    private readonly SpyCall spy = new();
    private readonly Writer writer;

    public WriteSessionTests()
    {
        writer = Writers.With(spy);
    }

    [Fact]
    public void The_workbook_op_methods_send_one_line_each()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("Sheet1");
            session.AddSheet("Data", position: 2);
            session.RenameSheet("Data", "Other");
            session.MoveSheet("Other", 1);
            session.SetSheetState("Other", "hidden");
            session.ActivateSheet("Sheet1");
            session.SetDefinedName("Total", "Sheet1!$A$1");
            session.SetDefinedName("Local", "1", scope: "Sheet1");
            session.RemoveDefinedName("Total");
            session.RemoveDefinedName("Local", scope: "Sheet1");
            session.Style(
                "All",
                font: new JsonObject { ["name"] = "Arial", ["vertical_align"] = "superscript" },
                fill: new JsonObject { ["pattern"] = "solid", ["foreground"] = "#FF0000" },
                border: new JsonObject { ["left"] = new JsonObject { ["style"] = "thin" }, ["diagonal_up"] = true },
                numberFormat: "0.00",
                alignment: new JsonObject { ["wrap_text"] = true },
                protection: new JsonObject { ["locked"] = true });
            session.Style("Plain");
            session.DeleteSheet("Other");
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addSheet\",\"name\":\"Sheet1\"}",
                "{\"op\":\"addSheet\",\"name\":\"Data\",\"position\":2}",
                "{\"op\":\"renameSheet\",\"sheet\":\"Data\",\"name\":\"Other\"}",
                "{\"op\":\"moveSheet\",\"sheet\":\"Other\",\"position\":1}",
                "{\"op\":\"setSheetState\",\"sheet\":\"Other\",\"state\":\"hidden\"}",
                "{\"op\":\"activateSheet\",\"sheet\":\"Sheet1\"}",
                "{\"op\":\"setDefinedName\",\"name\":\"Total\",\"formula\":\"Sheet1!$A$1\"}",
                "{\"op\":\"setDefinedName\",\"name\":\"Local\",\"formula\":\"1\",\"scope\":\"Sheet1\"}",
                "{\"op\":\"removeDefinedName\",\"name\":\"Total\"}",
                "{\"op\":\"removeDefinedName\",\"name\":\"Local\",\"scope\":\"Sheet1\"}",
                "{\"op\":\"style\",\"name\":\"All\",\"font\":{\"name\":\"Arial\",\"verticalAlign\":\"superscript\"},"
                    + "\"fill\":{\"pattern\":\"solid\",\"foreground\":\"#FF0000\"},"
                    + "\"border\":{\"left\":{\"style\":\"thin\"},\"diagonalUp\":true},"
                    + "\"numberFormat\":\"0.00\",\"alignment\":{\"wrapText\":true},\"protection\":{\"locked\":true}}",
                "{\"op\":\"style\",\"name\":\"Plain\"}",
                "{\"op\":\"deleteSheet\",\"sheet\":\"Other\"}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
        AssertOk(new WriteOutput(null, [new WriteOutputSheet("Sheet1", true, null, null, null)], new WriteOutputStylesPart(1, 0), [], null), result);
    }

    [Fact]
    public void The_content_op_methods_send_one_line_each_to_a_sheet_the_session_added()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Style("Bold", font: new JsonObject { ["bold"] = true });
            session.Rows("S", [new object?[] { "a", 1 }]);
            session.Cell("S", "A2", 5);
            session.Cell("S", "B2", "x", style: "Bold");
            session.Cell("S", "C2", null, style: "Bold");
            session.Cell("S", "D2", new DateOnly(2026, 12, 15));
            session.Cell("S", "E2", Cell.Formula("1+1"));
            session.StyleCell("S", "F2", "Bold");
            session.Merge("S", "D3:E3");
            session.ColumnWidth("S", "A:B", 20);
            session.FreezePanes("S", rows: 1, columns: 0);
            session.ProtectSheet("S", password: "p", salt: Salt, spinCount: 1, allow: new JsonObject { ["format_cells"] = true });
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addSheet\",\"name\":\"S\"}",
                "{\"op\":\"style\",\"name\":\"Bold\",\"font\":{\"bold\":true}}",
                "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[{\"cells\":[\"a\",1]}]}",
                "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A2\",\"value\":5}",
                "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"B2\",\"value\":\"x\",\"style\":\"Bold\"}",
                "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"C2\",\"value\":null,\"style\":\"Bold\"}",
                "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"D2\",\"date\":\"2026-12-15\"}",
                "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"E2\",\"formula\":\"1+1\"}",
                "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"F2\",\"style\":\"Bold\"}",
                "{\"op\":\"merge\",\"sheet\":\"S\",\"range\":\"D3:E3\"}",
                "{\"op\":\"columnWidth\",\"sheet\":\"S\",\"columns\":\"A:B\",\"width\":20}",
                "{\"op\":\"freezePanes\",\"sheet\":\"S\",\"rows\":1,\"columns\":0}",
                "{\"op\":\"protectSheet\",\"sheet\":\"S\",\"password\":\"p\",\"salt\":\"AAAAAAAAAAAAAAAAAAAAAA==\",\"spinCount\":1,\"allow\":{\"formatCells\":true}}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
        AssertOk(new WriteOutput(null, [new WriteOutputSheet("S", true, 1, 2, null)], new WriteOutputStylesPart(2, 1), [], null), result);
    }

    [Fact]
    public void The_content_op_methods_of_a_sheet_the_workbook_had_send_one_line_each()
    {
        var result = writer.OpenBytes(File.ReadAllBytes(Merged), session =>
        {
            session.Style("Bold", font: new JsonObject { ["bold"] = true });
            session.Unmerge("Sheet1", "A1:C1");
            session.Merge("Sheet1", "A1:C1", clearValues: true);
            session.RowHeight("Sheet1", 2, 30);
            session.RowHeight("Sheet1", 4, null);
            session.ColumnWidth("Sheet1", "C", null);
            session.Cell("Sheet1", "B2", "x", style: "Bold", replaceFormat: true);
            session.StyleCell("Sheet1", "C2", "Bold", replaceFormat: false);
            session.FreezePanes("Sheet1");
            session.UnprotectSheet("Sheet1");
            session.AppendRows("Sheet1", [new object?[] { "z" }]);
        });

        Assert.Equal(
            [
                "{\"op\":\"open\"}",
                "{\"op\":\"style\",\"name\":\"Bold\",\"font\":{\"bold\":true}}",
                "{\"op\":\"unmerge\",\"sheet\":\"Sheet1\",\"range\":\"A1:C1\"}",
                "{\"op\":\"merge\",\"sheet\":\"Sheet1\",\"range\":\"A1:C1\",\"clearValues\":true}",
                "{\"op\":\"rowHeight\",\"sheet\":\"Sheet1\",\"row\":2,\"height\":30}",
                "{\"op\":\"rowHeight\",\"sheet\":\"Sheet1\",\"row\":4,\"height\":null}",
                "{\"op\":\"columnWidth\",\"sheet\":\"Sheet1\",\"columns\":\"C\",\"width\":null}",
                "{\"op\":\"cell\",\"sheet\":\"Sheet1\",\"at\":\"B2\",\"value\":\"x\",\"style\":\"Bold\",\"replaceFormat\":true}",
                "{\"op\":\"cell\",\"sheet\":\"Sheet1\",\"at\":\"C2\",\"style\":\"Bold\",\"replaceFormat\":false}",
                "{\"op\":\"freezePanes\",\"sheet\":\"Sheet1\"}",
                "{\"op\":\"unprotectSheet\",\"sheet\":\"Sheet1\"}",
                "{\"op\":\"appendRows\",\"sheet\":\"Sheet1\",\"rows\":[{\"cells\":[\"z\"]}]}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
        AssertOk(new WriteOutput(null, [new WriteOutputSheet("Sheet1", false, 9, 9, "appendRows")], new WriteOutputStylesPart(5, 1), [], null), result);
    }

    [Fact]
    public void ReplaceRows_sends_one_row_as_one_replaceRows_op()
    {
        var result = writer.OpenBytes(File.ReadAllBytes(Merged), session => session.ReplaceRows("Sheet1", [new object?[] { "z" }]));

        Assert.Equal(
            ["{\"op\":\"open\"}", "{\"op\":\"replaceRows\",\"sheet\":\"Sheet1\",\"rows\":[{\"cells\":[\"z\"]}]}", "{\"op\":\"save\"}"],
            spy.Lines);
        AssertOk(new WriteOutput(null, [new WriteOutputSheet("Sheet1", false, 1, 1, "replaceRows")], new WriteOutputStylesPart(4, 0), [], null), result);
    }

    [Fact]
    public void A_required_argument_that_is_null_is_sent_as_null()
    {
        var result = writer.CreateBytes(session => session.RenameSheet(null!, "A"));

        Assert.Equal(["{\"op\":\"create\"}", "{\"op\":\"renameSheet\",\"sheet\":null,\"name\":\"A\"}", "{\"op\":\"save\"}"], spy.Lines);
        AssertRefused(
            "op_invalid",
            "the op has a value that is not a string",
            "{\"reason\":\"wrong_type\",\"op\":\"renameSheet\",\"hint\":\"a string\"}",
            "{\"line\":2,\"pointer\":\"/sheet\"}",
            0,
            result);
    }

    [Fact]
    public void A_style_of_StyleCell_that_is_null_is_sent_as_null()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.StyleCell("S", "A1", null!);
        });

        Assert.Equal(
            ["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A1\",\"style\":null}", "{\"op\":\"save\"}"],
            spy.Lines);
        AssertRefused(
            "op_invalid",
            "the op has a value that is not string",
            "{\"reason\":\"wrong_type\",\"op\":\"cell\",\"hint\":\"string\"}",
            "{\"line\":3,\"pointer\":\"\"}",
            1,
            result);
    }

    [Fact]
    public void Rows_that_are_null_are_sent_as_null()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Rows("S", null!);
        });

        Assert.Equal(
            ["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":null}"],
            spy.Lines);
        AssertRefused(
            "op_invalid",
            "the op has a value that is not an array",
            "{\"reason\":\"wrong_type\",\"op\":\"rows\",\"hint\":\"an array\"}",
            "{\"line\":3,\"pointer\":\"/rows\"}",
            1,
            result);
    }

    [Fact]
    public void A_column_that_is_null_is_sent_as_null()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Rows("S", [], columns: [null!]);
        });

        Assert.Equal(
            ["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[null],\"rows\":[]}"],
            spy.Lines);
        AssertRefused(
            "op_invalid",
            "the op is not a JSON object",
            "{\"reason\":\"not_object\",\"op\":\"rows\",\"hint\":\"\"}",
            "{\"line\":3,\"pointer\":\"/columns/0\"}",
            1,
            result);
    }

    [Fact]
    public void Rows_takes_sequences_JsonObjects_and_WriteRows()
    {
        List<string> events = [];
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Rows(
                "S",
                Recorded(
                    events,
                    new object?[] { new DateTime(2026, 12, 15, 1, 2, 3), null },
                    new List<object?> { true },
                    new JsonArray(1, "a"),
                    new JsonObject { ["row"] = 5, ["height"] = 30, ["cells"] = new JsonArray(new JsonObject { ["string"] = "x" }) },
                    new WriteRow([2], Number: 7)),
                columns: [new JsonObject { ["type"] = "auto" }]);
            session.Rows("S", []);
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addSheet\",\"name\":\"S\"}",
                "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[{\"type\":\"auto\"}],\"rows\":["
                    + "{\"cells\":[{\"datetime\":\"2026-12-15T01:02:03.000\"},null]},"
                    + "{\"cells\":[true]},"
                    + "{\"cells\":[1,\"a\"]},"
                    + "{\"row\":5,\"height\":30,\"cells\":[{\"string\":\"x\"}]},"
                    + "{\"row\":7,\"cells\":[2]}]}",
                "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[]}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
        Assert.Equal(["start", "end"], events);
        AssertOk(new WriteOutput(null, [new WriteOutputSheet("S", true, 1, 7, null)], new WriteOutputStylesPart(1, 0), [], null), result);
    }

    [Fact]
    public void A_column_is_sent_with_its_keys_in_camelCase()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Rows("S", [], columns: [new JsonObject { ["a_b"] = 1 }]);
        });

        Assert.Equal(
            ["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"rows\",\"sheet\":\"S\",\"columns\":[{\"aB\":1}],\"rows\":[]}"],
            spy.Lines);
        AssertRefused(
            "op_invalid",
            "the op has a key it does not take",
            "{\"reason\":\"unknown_key\",\"op\":\"rows\",\"hint\":\"\"}",
            "{\"line\":3,\"pointer\":\"/columns/0/aB\"}",
            1,
            result);
    }

    [Fact]
    public void A_JsonObject_given_to_two_Style_calls_is_sent_twice_and_is_not_changed()
    {
        var font = new JsonObject { ["vertical_align"] = "superscript" };

        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Style("A", font: font);
            session.Style("B", font: font);
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addSheet\",\"name\":\"S\"}",
                "{\"op\":\"style\",\"name\":\"A\",\"font\":{\"verticalAlign\":\"superscript\"}}",
                "{\"op\":\"style\",\"name\":\"B\",\"font\":{\"verticalAlign\":\"superscript\"}}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
        Assert.Equal("{\"vertical_align\":\"superscript\"}", font.ToJsonString());
        Assert.Null(font.Parent);
        AssertOk(new WriteOutput(null, [new WriteOutputSheet("S", true, null, null, null)], new WriteOutputStylesPart(1, 0), [], null), result);
    }

    [Fact]
    public void Rows_longer_than_64_KiB_are_sent_in_more_than_one_line()
    {
        var text = new string('a', 30);
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Rows("S", Enumerable.Range(0, 3000).Select(_ => new object?[] { text }));
        });

        const string Head = "{\"op\":\"rows\",\"sheet\":\"S\",\"rows\":[";
        var row = "{\"cells\":[\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"]}";
        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addSheet\",\"name\":\"S\"}",
                Head + string.Join(",", Enumerable.Repeat(row, 1455)) + "]}",
                Head + string.Join(",", Enumerable.Repeat(row, 1455)) + "]}",
                Head + string.Join(",", Enumerable.Repeat(row, 90)) + "]}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
        Assert.Equal(5, spy.Chunks.Count);
        AssertOk(new WriteOutput(null, [new WriteOutputSheet("S", true, 1, 3000, null)], new WriteOutputStylesPart(1, 0), [], null), result);
    }

    [Fact]
    public void Rows_refuses_an_element_that_is_not_a_row()
    {
        const string Dictionary = "a row is a dictionary; give a row with a number or a height as a WriteRow, or as a JsonObject";
        const string Tail = "; a row is a sequence of cells, a JsonObject or a WriteRow";
        (object? Row, string Message)[] cases =
        [
            (new Dictionary<string, object?> { ["cells"] = 1 }, Dictionary),
            (new Hashtable(), Dictionary),
            (new ReadOnlyOnly(), Dictionary),
            (new ExpandoObject(), Dictionary),
            ("ab", "a row is a System.String" + Tail),
            (null, "a row is null" + Tail),
            (5, "a row is a System.Int32" + Tail),
            (new Row(1, []), "a row is a XlsxGraft.Row" + Tail),
        ];

        writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            Assert.All(cases, refused => Assert.Equal(
                refused.Message,
                Assert.Throws<ArgumentException>(() => session.Rows("S", [refused.Row])).Message));
        });

        Assert.Equal(["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"save\"}"], spy.Lines);
    }

    [Fact]
    public void Cell_refuses_a_JsonObject_with_a_key_the_cell_op_sets()
    {
        var insensitive = new JsonObject(new JsonNodeOptions { PropertyNameCaseInsensitive = true }) { ["Sheet"] = "x" };
        (JsonObject Cell, string Key)[] cases =
        [
            (new JsonObject { ["op"] = "x" }, "op"),
            (new JsonObject { ["sheet"] = "x" }, "sheet"),
            (new JsonObject { ["at"] = "x" }, "at"),
            (insensitive, "sheet"),
        ];

        writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            Assert.All(cases, refused => Assert.Equal(
                $"the cell JsonObject has the key {refused.Key}, which the cell op sets",
                Assert.Throws<ArgumentException>(() => session.Cell("S", "A1", refused.Cell)).Message));
        });

        Assert.Equal(["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"save\"}"], spy.Lines);
    }

    [Fact]
    public void The_op_methods_throw_ArgumentException_for_a_value_JSON_cannot_write_and_for_a_style_given_twice()
    {
        writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            Assert.Equal(
                "a cell JsonObject has the key style and the style argument is given too; give only one of them",
                Assert.Throws<ArgumentException>(() => session.Cell("S", "A1", new JsonObject { ["style"] = "A" }, style: "B")).Message);
            Assert.Equal(
                "the value cannot be written as JSON: a JsonValue holds a System.DateTime; a JsonValue holds only a string, a bool, an integer from sbyte to ulong, a double, a float or parsed JSON",
                Assert.Throws<ArgumentException>(() => session.Cell("S", "A1", new JsonObject { ["date"] = JsonValue.Create(new DateTime(2026, 1, 1)) })).Message);
            Assert.Equal(
                "a column width is NaN or an infinity, which JSON cannot write",
                Assert.Throws<ArgumentException>(() => session.ColumnWidth("S", "A", double.NaN)).Message);
            Assert.Equal(
                "a row height is NaN or an infinity, which JSON cannot write",
                Assert.Throws<ArgumentException>(() => session.RowHeight("S", 1, double.PositiveInfinity)).Message);
            Assert.Equal(
                "a string holds a lone surrogate, which UTF-8 cannot encode",
                Assert.Throws<ArgumentException>(() => session.AddSheet("\uD800")).Message);
        });

        Assert.Equal(["{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"save\"}"], spy.Lines);
    }

    [Fact]
    public void The_replaceFormat_argument_is_written_after_the_key_of_the_cell_JsonObject_and_the_engine_uses_the_argument()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Style("Bold", font: new JsonObject { ["bold"] = true });
            session.Cell("S", "A1", new JsonObject { ["string"] = "x", ["style"] = "Bold", ["replace_format"] = true }, replaceFormat: false);
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addSheet\",\"name\":\"S\"}",
                "{\"op\":\"style\",\"name\":\"Bold\",\"font\":{\"bold\":true}}",
                "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A1\",\"string\":\"x\",\"style\":\"Bold\",\"replaceFormat\":true,\"replaceFormat\":false}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
        AssertOk(new WriteOutput(null, [new WriteOutputSheet("S", true, 1, 1, null)], new WriteOutputStylesPart(2, 1), [], null), result);
    }

    [Fact]
    public void The_engine_uses_a_true_replaceFormat_argument_and_not_the_false_key_and_refuses_it_on_an_added_sheet()
    {
        var result = writer.CreateBytes(session =>
        {
            session.AddSheet("S");
            session.Style("Bold", font: new JsonObject { ["bold"] = true });
            session.Cell("S", "A1", new JsonObject { ["string"] = "x", ["style"] = "Bold", ["replace_format"] = false }, replaceFormat: true);
        });

        Assert.Equal(
            [
                "{\"op\":\"create\"}",
                "{\"op\":\"addSheet\",\"name\":\"S\"}",
                "{\"op\":\"style\",\"name\":\"Bold\",\"font\":{\"bold\":true}}",
                "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A1\",\"string\":\"x\",\"style\":\"Bold\",\"replaceFormat\":false,\"replaceFormat\":true}",
                "{\"op\":\"save\"}",
            ],
            spy.Lines);
        AssertRefused(
            "op_refused",
            "`replaceFormat` replaces a cell format the workbook has, and a sheet the session added has none",
            "{\"reason\":\"format_replace_on_added_sheet\",\"op\":\"cell\",\"hint\":\"\"}",
            "{\"line\":4,\"pointer\":\"/replaceFormat\"}",
            2,
            result);
    }

    [Fact]
    public void Once_the_session_has_stopped_the_op_methods_send_nothing()
    {
        var result = writer.CreateBytes(session =>
        {
            session.RawOp(new JsonObject { ["op"] = "addSheet" });
            Assert.True(session.Stopped());

            session.AddSheet("A");
            session.RenameSheet("A", "B");
            session.DeleteSheet("A");
            session.MoveSheet("A", 1);
            session.SetSheetState("A", "hidden");
            session.ActivateSheet("A");
            session.SetDefinedName("N", "1");
            session.RemoveDefinedName("N");
            session.Style("S");
            session.Rows("A", []);
            session.AppendRows("A", []);
            session.ReplaceRows("A", []);
            session.Cell("A", "A1", 1);
            session.StyleCell("A", "A1", "S");
            session.Merge("A", "A1:B1");
            session.Unmerge("A", "A1:B1");
            session.ColumnWidth("A", "A", 1);
            session.RowHeight("A", 1, 1);
            session.FreezePanes("A");
            session.ProtectSheet("A");
            session.UnprotectSheet("A");
            session.AddTable("A", "T", "A1", ["a"]);
            session.AutoFilter("A", "A1:B1");
            session.Hyperlink("A", "A1", url: "https://example.com/");
            session.Note("A", "A1", "x");
        });

        Assert.Equal(["{\"op\":\"create\"}", "{\"op\":\"addSheet\"}"], spy.Lines);
        AssertRefused(
            "op_invalid",
            "the op has no `name`",
            "{\"reason\":\"required\",\"op\":\"addSheet\",\"hint\":\"name\"}",
            "{\"line\":2,\"pointer\":\"\"}",
            0,
            result);
    }

    [Fact]
    public void Stop_counts_the_calls_of_the_op_methods_including_one_that_threw()
    {
        var result = writer.CreateBytes(session =>
        {
            session.RawOp(new JsonObject { ["op"] = "addSheet", ["name"] = "S" });
            Assert.Throws<ArgumentException>(() => session.Cell("S", "B1", 1m));
            session.StyleCell("S", "A1", "Missing");
            session.AddSheet("T");
        });

        AssertRefused(
            "op_invalid",
            "the op names a style that no earlier `style` op declared",
            "{\"reason\":\"style_undeclared\",\"op\":\"cell\",\"hint\":\"\"}",
            "{\"line\":3,\"pointer\":\"/style\"}",
            2,
            result);
    }

    [Fact]
    public void WriteSession_has_only_the_public_methods_and_parameters_listed()
    {
        var context = new NullabilityInfoContext();
        var actual = typeof(WriteSession)
            .GetMethods(BindingFlags.Public | BindingFlags.Instance | BindingFlags.DeclaredOnly)
            .Select(method => $"{Name(method.ReturnType)} {method.Name}({string.Join(", ", method.GetParameters().Select(parameter => Parameter(context, parameter)))})")
            .Order(StringComparer.Ordinal);

        Assert.Equal(
            [
                "Boolean Stopped()",
                "Void ActivateSheet(String sheet)",
                "Void AddSheet(String name, Int32? position = null)",
                "Void AddTable(String sheet, String name, String at, IEnumerable<String> columns, Int32? lastRow = null, String? tableStyle = null, Boolean? filterButtons = null)",
                "Void AppendRows(String sheet, IEnumerable<Object?> rows, IEnumerable<JsonObject>? columns = null)",
                "Void AutoFilter(String sheet, String? range)",
                "Void Cell(String sheet, String at, Object? value, String? style = null, Boolean? replaceFormat = null)",
                "Void ColumnWidth(String sheet, String columns, Double? width)",
                "Void DeleteSheet(String sheet)",
                "Void FreezePanes(String sheet, Int32? rows = null, Int32? columns = null)",
                "Void Hyperlink(String sheet, String range, String? url = null, JsonObject? target = null, String? definedName = null, String? tooltip = null)",
                "Void Merge(String sheet, String range, Boolean? clearValues = null)",
                "Void MoveSheet(String sheet, Int32 position)",
                "Void Note(String sheet, String at, String text, String? author = null)",
                "Void ProtectSheet(String sheet, String? password = null, String? salt = null, Int32? spinCount = null, JsonObject? allow = null)",
                "Void RawOp(JsonObject op)",
                "Void RemoveDefinedName(String name, String? scope = null)",
                "Void RenameSheet(String sheet, String name)",
                "Void ReplaceRows(String sheet, IEnumerable<Object?> rows, IEnumerable<JsonObject>? columns = null)",
                "Void RowHeight(String sheet, Int32 row, Double? height)",
                "Void Rows(String sheet, IEnumerable<Object?> rows, IEnumerable<JsonObject>? columns = null)",
                "Void SetDefinedName(String name, String formula, String? scope = null)",
                "Void SetSheetState(String sheet, String state)",
                "Void Style(String name, JsonObject? font = null, JsonObject? fill = null, JsonObject? border = null, String? numberFormat = null, JsonObject? alignment = null, JsonObject? protection = null)",
                "Void StyleCell(String sheet, String at, String style, Boolean? replaceFormat = null)",
                "Void Unmerge(String sheet, String range)",
                "Void UnprotectSheet(String sheet)",
            ],
            actual);
    }

    private static string Parameter(NullabilityInfoContext context, ParameterInfo parameter)
    {
        var info = context.Create(parameter);
        var type = Name(parameter.ParameterType);
        if (!parameter.ParameterType.IsValueType)
        {
            if (parameter.ParameterType.IsGenericType)
            {
                type = string.Create(CultureInfo.InvariantCulture, $"{Short(parameter.ParameterType)}<{Name(parameter.ParameterType.GetGenericArguments()[0])}{Mark(info.GenericTypeArguments[0])}>");
            }

            type += Mark(info);
        }

        return $"{type} {parameter.Name}{(parameter.HasDefaultValue ? $" = {parameter.DefaultValue ?? "null"}" : "")}";
    }

    private static string Mark(NullabilityInfo info) => info.WriteState == NullabilityState.Nullable ? "?" : "";

    private static string Short(Type type) => type.Name.Split('`')[0];

    private static string Name(Type type) =>
        Nullable.GetUnderlyingType(type) is { } value ? value.Name + "?"
        : type.IsGenericType ? $"{Short(type)}<{Name(type.GetGenericArguments()[0])}>"
        : type.Name;

    private static void AssertOk(WriteOutput expected, Result<WriteOutput> result)
    {
        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Equal(expected, result.Value! with { Workbook = null });
        Assert.NotNull(result.Value!.Workbook);
    }

    private static void AssertRefused(string code, string message, string args, string location, int call, Result<WriteOutput> result)
    {
        Assert.False(result.Success);
        Assert.Null(result.Error);
        Assert.Equal(
            [new Diagnostic(code, "error", message) { Args = JsonElement.Parse(args), Location = JsonElement.Parse(location) }],
            result.Diagnostics);
        Assert.Equal(new WriteOutput(null, [], null, [], new WriteOutputStop(call, null)), result.Value);
    }

    private static IEnumerable<object?> Recorded(List<string> events, params object?[] rows)
    {
        events.Add("start");
        try
        {
            foreach (var row in rows)
            {
                yield return row;
            }
        }
        finally
        {
            events.Add("end");
        }
    }

    // A dictionary that implements IReadOnlyDictionary only.
    private sealed class ReadOnlyOnly : IReadOnlyDictionary<string, object?>
    {
        private readonly ReadOnlyDictionary<string, object?> held = new(new Dictionary<string, object?>());

        public int Count => held.Count;

        public IEnumerable<string> Keys => held.Keys;

        public IEnumerable<object?> Values => held.Values;

        public object? this[string key] => held[key];

        public bool ContainsKey(string key) => held.ContainsKey(key);

        public bool TryGetValue(string key, out object? value) => held.TryGetValue(key, out value);

        public IEnumerator<KeyValuePair<string, object?>> GetEnumerator() => held.GetEnumerator();

        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
    }
}
