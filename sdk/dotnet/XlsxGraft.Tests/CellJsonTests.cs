using System.Numerics;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class CellJsonTests
{
    private const string Listed = "a cell value is null, a string, a bool, an integer from sbyte to ulong, a double, a float, a DateOnly, a DateTime, a DateTimeOffset, a TimeOnly, a TimeSpan, a CellError or a JsonNode, not ";

    [Fact]
    public void Write_writes_null_strings_booleans_and_numbers_as_they_are()
    {
        object?[] values = [null, "売上", true, (sbyte)-1, (byte)2, (short)-3, (ushort)4, -5, 6U, long.MinValue, ulong.MaxValue, 1.5, 0.1f];

        Assert.Equal(
            ["null", "\"売上\"", "true", "-1", "2", "-3", "4", "-5", "6", "-9223372036854775808", "18446744073709551615", "1.5", "0.1"],
            values.Select(Written));
    }

    [Fact]
    public void Write_writes_dates_times_and_errors_as_tagged_cells()
    {
        Assert.Equal("{\"date\":\"0005-01-02\"}", Written(new DateOnly(5, 1, 2)));
        Assert.Equal("{\"time\":\"09:05:07.250\"}", Written(new TimeOnly(9, 5, 7, 250).Add(TimeSpan.FromTicks(9999))));
        Assert.Equal("{\"error\":\"#N/A\"}", Written(new CellError("#N/A")));
    }

    [Theory]
    [InlineData(DateTimeKind.Unspecified)]
    [InlineData(DateTimeKind.Utc)]
    [InlineData(DateTimeKind.Local)]
    public void Write_writes_the_wall_clock_time_of_a_DateTime_of_any_kind_truncated_to_milliseconds(DateTimeKind kind)
    {
        var value = DateTime.SpecifyKind(new DateTime(2026, 12, 15, 9, 5, 7, 250).AddTicks(9999), kind);

        Assert.Equal("{\"datetime\":\"2026-12-15T09:05:07.250\"}", Written(value));
    }

    [Fact]
    public void Write_writes_the_wall_clock_time_of_a_DateTimeOffset_in_its_own_offset()
    {
        var value = new DateTimeOffset(2026, 12, 15, 0, 30, 0, TimeSpan.FromHours(5));

        Assert.Equal("{\"datetime\":\"2026-12-15T00:30:00.000\"}", Written(value));
    }

    [Theory]
    [InlineData(1_305_000_000_000L, "36:15:00.000")]
    [InlineData(-15_000_000L, "-0:00:01.500")]
    [InlineData(-19_999L, "-0:00:00.001")]
    [InlineData(-5_000L, "0:00:00.000")]
    [InlineData(0L, "0:00:00.000")]
    [InlineData(long.MinValue, "-256204778:48:05.477")]
    [InlineData(long.MaxValue, "256204778:48:05.477")]
    public void Write_writes_a_TimeSpan_as_hours_minutes_and_seconds_truncated_toward_zero(long ticks, string text)
    {
        Assert.Equal("{\"duration\":\"" + text + "\"}", Written(TimeSpan.FromTicks(ticks)));
    }

    [Fact]
    public void Write_writes_a_JsonNode_with_its_keys_in_camelCase()
    {
        var snake = new JsonObject { ["row_height"] = new JsonArray(new JsonObject { ["a_b"] = 1 }) };
        var camel = new JsonObject { ["rowHeight"] = new JsonArray(new JsonObject { ["aB"] = 1 }) };

        Assert.Equal("{\"rowHeight\":[{\"aB\":1}]}", Written(snake));
        Assert.Equal("{\"rowHeight\":[{\"aB\":1}]}", Written(camel));
        Assert.Equal("[1,\"a_b\"]", Written(new JsonArray(1, "a_b")));
        Assert.Equal("\"a_b\"", Written(JsonValue.Create("a_b")));
    }

    [Fact]
    public void Write_throws_ArgumentException_for_NaN_and_the_infinities()
    {
        object[] values = [double.NaN, double.PositiveInfinity, double.NegativeInfinity, float.NaN, float.PositiveInfinity];

        Assert.All(values, value => Assert.Equal("a cell value is NaN or an infinity, which JSON cannot write", Refused(value)));
    }

    [Fact]
    public void Write_throws_ArgumentException_for_a_decimal_saying_how_to_convert_it()
    {
        Assert.Equal(Listed + "System.Decimal; convert a decimal with (double)", Refused(1.5m));
    }

    [Fact]
    public void Write_throws_ArgumentException_for_a_value_of_a_type_a_cell_does_not_take()
    {
        Assert.Equal(Listed + "System.DayOfWeek", Refused(DayOfWeek.Monday));
        Assert.Equal(Listed + "System.Char", Refused('c'));
        Assert.Equal(Listed + "System.Guid", Refused(Guid.Empty));
        Assert.Equal(Listed + "System.Int128", Refused((Int128)1));
        Assert.Equal(Listed + "System.Numerics.BigInteger", Refused(BigInteger.One));
        Assert.Equal(Listed + "System.Half", Refused((Half)1));
        Assert.Equal(Listed + "System.IntPtr", Refused((nint)1));
        Assert.Equal(Listed + "System.Collections.Generic.Dictionary`2[System.String,System.Int32]", Refused(new Dictionary<string, int>()));
        var anonymous = new { A = 1 };
        Assert.Equal(Listed + anonymous.GetType(), Refused(anonymous));
    }

    [Fact]
    public void Write_throws_ArgumentException_for_a_lone_surrogate()
    {
        const string Surrogate = "a string holds a lone surrogate, which UTF-8 cannot encode";

        Assert.Equal(Surrogate, Refused("a\uD800"));
        Assert.Equal(Surrogate, Refused(new CellError("\uDC00")));
    }

    private static string Written(object? value) => JsonLine.Of(writer => CellJson.Write(writer, value));

    private static string Refused(object value) => Assert.Throws<ArgumentException>(() => Written(value)).Message;
}
