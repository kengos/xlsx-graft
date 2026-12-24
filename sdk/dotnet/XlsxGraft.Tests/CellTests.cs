using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class CellTests
{
    [Fact]
    public void Each_function_returns_the_tagged_cell_of_its_name()
    {
        Assert.Equal("{\"string\":\"a\"}", Cell.String("a").ToJsonString());
        Assert.Equal("{\"number\":1.5}", Cell.Number(1.5).ToJsonString());
        Assert.Equal("{\"bool\":false}", Cell.Bool(false).ToJsonString());
        Assert.Equal("{\"date\":\"2026-12-15\"}", Cell.Date("2026-12-15").ToJsonString());
        Assert.Equal("{\"time\":\"09:05:07\"}", Cell.Time("09:05:07").ToJsonString());
        Assert.Equal("{\"datetime\":\"2026-12-15T09:05:07\"}", Cell.DateTime("2026-12-15T09:05:07").ToJsonString());
        Assert.Equal("{\"duration\":\"36:15:00\"}", Cell.Duration("36:15:00").ToJsonString());
        Assert.Equal("{\"duration\":\"36:15:00.000\"}", Cell.Duration(new TimeSpan(1, 12, 15, 0)).ToJsonString());
        Assert.Equal("{\"error\":\"#N/A\"}", Cell.Error("#N/A").ToJsonString());
        Assert.Equal("{\"value\":5}", Cell.Value(5).ToJsonString());
        Assert.Equal("{\"formula\":\"x\"}", Cell.Formula("x").ToJsonString());
    }

    [Fact]
    public void Each_function_adds_the_style_after_the_value()
    {
        Assert.Equal("{\"string\":\"a\",\"style\":\"S\"}", Cell.String("a", "S").ToJsonString());
        Assert.Equal("{\"number\":1,\"style\":\"S\"}", Cell.Number(1, "S").ToJsonString());
        Assert.Equal("{\"bool\":true,\"style\":\"S\"}", Cell.Bool(true, "S").ToJsonString());
        Assert.Equal("{\"date\":\"d\",\"style\":\"S\"}", Cell.Date("d", "S").ToJsonString());
        Assert.Equal("{\"time\":\"t\",\"style\":\"S\"}", Cell.Time("t", "S").ToJsonString());
        Assert.Equal("{\"datetime\":\"dt\",\"style\":\"S\"}", Cell.DateTime("dt", "S").ToJsonString());
        Assert.Equal("{\"duration\":\"du\",\"style\":\"S\"}", Cell.Duration("du", "S").ToJsonString());
        Assert.Equal("{\"duration\":\"0:00:01.000\",\"style\":\"S\"}", Cell.Duration(TimeSpan.FromSeconds(1), "S").ToJsonString());
        Assert.Equal("{\"error\":\"e\",\"style\":\"S\"}", Cell.Error("e", "S").ToJsonString());
        Assert.Equal("{\"value\":\"v\",\"style\":\"S\"}", Cell.Value("v", "S").ToJsonString());
        Assert.Equal("{\"formula\":\"x\",\"result\":6,\"array\":\"A1:A3\",\"style\":\"H\"}", Cell.Formula("x", result: 6, array: "A1:A3", style: "H").ToJsonString());
    }

    [Fact]
    public void A_null_value_keeps_its_key_and_Formula_keeps_false_and_empty_strings()
    {
        Assert.Equal("{\"value\":null}", Cell.Value(null).ToJsonString());
        Assert.Equal("{\"string\":null}", Cell.String(null!).ToJsonString());
        Assert.Equal("{\"formula\":\"x\",\"result\":false,\"array\":\"\",\"style\":\"\"}", Cell.Formula("x", result: false, array: "", style: "").ToJsonString());
    }

    [Fact]
    public void Each_call_returns_a_new_object()
    {
        Assert.NotSame(Cell.String("a"), Cell.String("a"));
        Assert.NotSame(Cell.Formula("x"), Cell.Formula("x"));
    }

    [Fact]
    public void Value_takes_each_type_of_a_JSON_value()
    {
        object[] values = ["a", true, (sbyte)-1, (byte)2, (short)-3, (ushort)4, -5, 6U, -7L, ulong.MaxValue, 1.5, 0.1f];

        Assert.Equal(
            [
                "{\"value\":\"a\"}",
                "{\"value\":true}",
                "{\"value\":-1}",
                "{\"value\":2}",
                "{\"value\":-3}",
                "{\"value\":4}",
                "{\"value\":-5}",
                "{\"value\":6}",
                "{\"value\":-7}",
                "{\"value\":18446744073709551615}",
                "{\"value\":1.5}",
                "{\"value\":0.1}",
            ],
            values.Select(value => Cell.Value(value).ToJsonString()));
    }

    [Fact]
    public void Value_and_the_result_of_Formula_hold_a_copy_of_a_JsonNode()
    {
        var node = new JsonArray(1);
        var parent = new JsonObject { ["a"] = node };

        var value = Cell.Value(node);
        var formula = Cell.Formula("x", result: node);

        Assert.Equal("{\"value\":[1]}", value.ToJsonString());
        Assert.Equal("{\"formula\":\"x\",\"result\":[1]}", formula.ToJsonString());
        Assert.Same(parent, node.Parent);
        Assert.NotSame(node, value["value"]);
        Assert.NotSame(node, formula["result"]);
    }

    [Fact]
    public void Value_and_the_result_of_Formula_throw_ArgumentException_for_a_value_of_a_type_Cell_Value_does_not_take()
    {
        const string Taken = "Cell.Value takes null, a string, a bool, an integer from sbyte to ulong, a double, a float or a JsonNode, not ";
        const string Instead = "; give the value to the op method, or use Cell.Date and the like";

        var date = Assert.Throws<ArgumentException>(() => Cell.Value(new DateOnly(2026, 12, 15)));
        var money = Assert.Throws<ArgumentException>(() => Cell.Value(1m));
        var result = Assert.Throws<ArgumentException>(() => Cell.Formula("x", result: 'c'));

        Assert.Equal(Taken + "System.DateOnly" + Instead, date.Message);
        Assert.Equal(Taken + "System.Decimal" + Instead, money.Message);
        Assert.Equal("the result of Cell.Formula is null, a string, a bool, an integer from sbyte to ulong, a double, a float or a JsonNode, not System.Char", result.Message);
    }

    [Fact]
    public void A_JsonValue_holding_a_decimal_is_refused_when_the_cell_is_written()
    {
        var cell = Cell.Value(JsonValue.Create(1.5m));

        var error = Assert.Throws<ArgumentException>(() => JsonLine.Of(writer => CellJson.Write(writer, cell)));

        Assert.Equal(
            "the value cannot be written as JSON: a JsonValue holds a System.Decimal; a JsonValue holds only a string, a bool, an integer from sbyte to ulong, a double, a float or parsed JSON; convert a decimal with (double)",
            error.Message);
    }

    [Fact]
    public void Number_takes_NaN_which_is_refused_when_the_cell_is_written()
    {
        var cell = Cell.Number(double.NaN);

        var error = Assert.Throws<ArgumentException>(() => JsonLine.Of(writer => CellJson.Write(writer, cell)));

        Assert.Equal(
            "the value cannot be written as JSON: .NET number values such as positive and negative infinity cannot be written as valid JSON. To make it work when using 'JsonSerializer', consider specifying 'JsonNumberHandling.AllowNamedFloatingPointLiterals' (see https://learn.microsoft.com/dotnet/api/system.text.json.serialization.jsonnumberhandling).",
            error.Message);
    }
}
