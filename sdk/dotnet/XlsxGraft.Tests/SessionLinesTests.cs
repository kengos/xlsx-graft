using System.Text;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class SessionLinesTests
{
    [Fact]
    public void Create_leaves_out_a_default_that_is_not_given_and_rules_of_which_none_is_given()
    {
        Assert.Equal("{\"op\":\"create\"}", Text(SessionLines.Create(null, null, null, null, null, null)));
    }

    [Fact]
    public void Create_writes_an_empty_default_and_a_rule_that_is_an_empty_list()
    {
        Assert.Equal(
            "{\"op\":\"create\",\"default\":{},\"rules\":{\"targets\":[]}}",
            Text(SessionLines.Create(new JsonObject(), [], null, null, null, null)));
    }

    [Theory]
    [InlineData(0, "{\"targets\":[\"a\"]}")]
    [InlineData(1, "{\"bestEffort\":[\"a\"]}")]
    [InlineData(2, "{\"functions\":{\"allow\":[\"a\"]}}")]
    [InlineData(3, "{\"parts\":{\"allow\":[\"a\"]}}")]
    [InlineData(4, "{\"failOn\":\"a\"}")]
    public void Open_writes_the_rules_when_only_one_is_given(int given, string rules)
    {
        string[]? List(int index) => given == index ? ["a"] : null;

        var line = SessionLines.Open(List(0), List(1), List(2), List(3), given == 4 ? "a" : null);

        Assert.Equal("{\"op\":\"open\",\"rules\":" + rules + "}", Text(line));
    }

    [Fact]
    public void Open_leaves_out_rules_of_which_none_is_given()
    {
        Assert.Equal("{\"op\":\"open\"}", Text(SessionLines.Open(null, null, null, null, null)));
    }

    [Fact]
    public void Save_writes_properties_only_for_the_dates_given()
    {
        var date = new DateTimeOffset(2026, 12, 15, 0, 0, 0, TimeSpan.Zero);

        Assert.Equal("{\"op\":\"save\"}", Text(SessionLines.Save(null, null)));
        Assert.Equal("{\"op\":\"save\",\"properties\":{\"created\":\"2026-12-15T00:00:00Z\"}}", Text(SessionLines.Save(date, null)));
        Assert.Equal("{\"op\":\"save\",\"properties\":{\"modified\":\"2026-12-15T00:00:00Z\"}}", Text(SessionLines.Save(null, date)));
    }

    [Fact]
    public void Create_throws_ArgumentException_for_a_default_that_JSON_cannot_write()
    {
        var error = Assert.Throws<ArgumentException>(
            () => SessionLines.Create(new JsonObject { ["row_height"] = double.NaN }, null, null, null, null, null));

        Assert.Null(error.ParamName);
        Assert.StartsWith("the value cannot be written as JSON: ", error.Message, StringComparison.Ordinal);
    }

    private static string Text(byte[] line) => Encoding.UTF8.GetString(line);
}
