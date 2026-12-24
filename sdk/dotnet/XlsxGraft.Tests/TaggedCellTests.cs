using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class TaggedCellTests
{
    [Fact]
    public void WriteMembers_writes_a_value_that_is_neither_a_JsonObject_nor_sent_with_a_tag_under_the_key_value()
    {
        Assert.Equal("{\"value\":5}", Written(5, null));
        Assert.Equal("{\"value\":null}", Written(null, null));
        Assert.Equal("{\"value\":\"a\",\"style\":\"S\"}", Written("a", "S"));
        Assert.Equal("{\"value\":[1]}", Written(new JsonArray(1), null));
        Assert.Equal("{\"value\":\"a\"}", Written(JsonValue.Create("a"), null));
    }

    [Fact]
    public void WriteMembers_writes_the_tag_of_a_date_or_an_error_as_a_member()
    {
        Assert.Equal("{\"date\":\"2026-12-15\"}", Written(new DateOnly(2026, 12, 15), null));
        Assert.Equal("{\"error\":\"#N/A\",\"style\":\"S\"}", Written(new CellError("#N/A"), "S"));
    }

    [Fact]
    public void WriteMembers_writes_the_members_of_a_JsonObject_and_the_style_given()
    {
        var cell = new JsonObject { ["formula"] = "x", ["some_key"] = 1 };

        Assert.Equal("{\"formula\":\"x\",\"someKey\":1}", Written(cell, null));
        Assert.Equal("{\"formula\":\"x\",\"someKey\":1,\"style\":\"S\"}", Written(cell, "S"));
        Assert.Equal("{\"style\":\"A\"}", Written(new JsonObject { ["style"] = "A" }, null));
    }

    [Fact]
    public void WriteMembers_throws_ArgumentException_when_the_JsonObject_has_the_key_style_and_the_style_argument_is_given()
    {
        JsonObject[] cells = [new JsonObject { ["style"] = "A" }, new JsonObject { ["style"] = null }];

        Assert.All(cells, cell => Assert.Equal(
            "a cell JsonObject has the key style and the style argument is given too; give only one of them",
            Assert.Throws<ArgumentException>(() => Written(cell, "B")).Message));
    }

    [Fact]
    public void WriteMembers_throws_ArgumentException_for_a_lone_surrogate_in_the_style_or_the_text()
    {
        const string Surrogate = "a string holds a lone surrogate, which UTF-8 cannot encode";

        Assert.Equal(Surrogate, Assert.Throws<ArgumentException>(() => Written(1, "\uD800")).Message);
        Assert.Equal(Surrogate, Assert.Throws<ArgumentException>(() => Written(new CellError("\uD800"), null)).Message);
    }

    private static string Written(object? value, string? style) => JsonLine.Of(writer =>
    {
        writer.WriteStartObject();
        TaggedCell.WriteMembers(writer, value, style);
        writer.WriteEndObject();
    });
}
