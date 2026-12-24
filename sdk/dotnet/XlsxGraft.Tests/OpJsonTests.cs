using System.Buffers;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class OpJsonTests
{
    [Fact]
    public void Line_writes_one_line_and_changes_no_key_unless_camel_is_asked_for()
    {
        var node = JsonNode.Parse("{\n \"row_height\": [ { \"a_b\": null, \"row_2\": \"c_d\" }, 1.5, true ]\n}")!;

        Assert.Equal("{\"row_height\":[{\"a_b\":null,\"row_2\":\"c_d\"},1.5,true]}", Text(OpJson.Line(node, camel: false)));
        Assert.Equal("{\"rowHeight\":[{\"aB\":null,\"row2\":\"c_d\"},1.5,true]}", Text(OpJson.Line(node, camel: true)));
        Assert.Equal("{\"row_height\":[{\"a_b\":null,\"row_2\":\"c_d\"},1.5,true]}", node.ToJsonString());
    }

    [Theory]
    [InlineData("a__b", "a_B")]
    [InlineData("a_", "a_")]
    [InlineData("_a_bc", "ABc")]
    [InlineData("a_B_c", "a_BC")]
    public void Camel_removes_an_underscore_before_an_ASCII_lowercase_letter_or_digit_and_writes_it_in_uppercase(string key, string written)
    {
        Assert.Equal("{\"" + written + "\":1}", Text(OpJson.Line(new JsonObject { [key] = 1 }, camel: true)));
    }

    [Fact]
    public void Line_writes_null_as_null()
    {
        Assert.Equal("null", Text(OpJson.Line(null, camel: false)));
    }

    [Fact]
    public void Line_keeps_the_text_as_UTF_8()
    {
        Assert.Equal("\"売上 <&'>\"", Text(OpJson.Line("売上 <&'>", camel: false)));
    }

    [Fact]
    public void Line_escapes_a_character_outside_the_Basic_Multilingual_Plane()
    {
        // The encoder of System.Text.Json has no setting that keeps such a
        // character as UTF-8; the engine reads the escape as the character.
        Assert.Equal("\"\\uD842\\uDFB7\"", Text(OpJson.Line("𠮷", camel: false)));
    }

    [Fact]
    public void Line_throws_ArgumentException_for_what_JSON_cannot_write()
    {
        var deep = new JsonObject();
        var inner = deep;
        for (var depth = 0; depth < 2000; depth++)
        {
            var next = new JsonObject();
            inner["a"] = next;
            inner = next;
        }

        JsonNode[] nodes =
        [
            deep,
            new JsonObject { ["v"] = double.NaN },
            new JsonObject { ["v"] = double.PositiveInfinity },
            new JsonObject { ["v"] = JsonValue.Create(typeof(int)) },
            new JsonArray("a\uD800"),
            new JsonObject { ["\uDC00"] = 1 },
            JsonNode.Parse("{\"v\":\"\\ud800\"}")!,
            JsonNode.Parse("{\"a\":1,\"a\":2}")!,
        ];

        Assert.All(nodes, node =>
        {
            var error = Assert.Throws<ArgumentException>(() => OpJson.Line(node, camel: false));
            Assert.Null(error.ParamName);
            Assert.StartsWith("the value cannot be written as JSON: ", error.Message, StringComparison.Ordinal);
        });
    }

    [Fact]
    public void Members_writes_the_members_into_the_object_the_writer_started()
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer, OpJson.Options))
        {
            writer.WriteStartObject();
            writer.WriteString("op", "cell");
            OpJson.Members(writer, new JsonObject { ["row_height"] = new JsonObject { ["a_b"] = 1 }, ["v"] = null }, camel: true);
            writer.WriteEndObject();
        }

        Assert.Equal("{\"op\":\"cell\",\"rowHeight\":{\"aB\":1},\"v\":null}", Encoding.UTF8.GetString(buffer.WrittenSpan));
    }

    [Fact]
    public void Members_throws_ArgumentException_for_what_JSON_cannot_write()
    {
        using var writer = new Utf8JsonWriter(new ArrayBufferWriter<byte>(), OpJson.Options);
        writer.WriteStartObject();

        var error = Assert.Throws<ArgumentException>(() => OpJson.Members(writer, new JsonObject { ["a\uD800"] = 1 }, camel: false));

        Assert.Equal("the value cannot be written as JSON: a string holds a lone surrogate, which UTF-8 cannot encode", error.Message);
    }

    [Fact]
    public void Line_writes_a_JsonValue_holding_a_JSON_value_or_parsed_JSON()
    {
        var values = new JsonArray(
            JsonValue.Create("a"),
            JsonValue.Create(true),
            JsonValue.Create((sbyte)-1),
            JsonValue.Create((byte)2),
            JsonValue.Create((short)-3),
            JsonValue.Create((ushort)4),
            JsonValue.Create(-5),
            JsonValue.Create(6U),
            JsonValue.Create(-7L),
            JsonValue.Create(8UL),
            JsonValue.Create(1.5),
            JsonValue.Create(2.5f),
            JsonNode.Parse("1.50"),
            JsonValue.Create(JsonElement.Parse("\"x\"")));

        Assert.Equal("[\"a\",true,-1,2,-3,4,-5,6,-7,8,1.5,2.5,1.50,\"x\"]", Text(OpJson.Line(values, camel: false)));
    }

    [Fact]
    public void Line_throws_ArgumentException_for_a_JsonValue_holding_a_value_of_a_type_that_is_not_a_JSON_value()
    {
        (JsonNode Node, string Held)[] cases =
        [
            (JsonValue.Create(1.5m), "System.Decimal; " + Only + "; convert a decimal with (double)"),
            (JsonValue.Create(new DateTime(2026, 12, 15)), "System.DateTime; " + Only),
            (JsonValue.Create(DateTimeOffset.UnixEpoch), "System.DateTimeOffset; " + Only),
            (JsonValue.Create(Guid.Empty), "System.Guid; " + Only),
            (JsonValue.Create('c'), "System.Char; " + Only),
            (JsonValue.Create(typeof(int))!, "System.RuntimeType; " + Only),
        ];

        Assert.All(cases, one => Assert.Equal(
            "the value cannot be written as JSON: a JsonValue holds a " + one.Held,
            Assert.Throws<ArgumentException>(() => OpJson.Line(new JsonObject { ["v"] = one.Node }, camel: false)).Message));
    }

    private const string Only = "a JsonValue holds only a string, a bool, an integer from sbyte to ulong, a double, a float or parsed JSON";

    private static string Text(byte[] line) => Encoding.UTF8.GetString(line);
}
