using System.Text;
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

    private static string Text(byte[] line) => Encoding.UTF8.GetString(line);
}
