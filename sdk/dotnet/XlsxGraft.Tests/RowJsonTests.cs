namespace XlsxGraft.Tests;

public sealed class RowJsonTests
{
    [Fact]
    public void Write_writes_the_cells_and_leaves_out_a_number_and_a_height_not_given()
    {
        Assert.Equal("{\"cells\":[1,null,\"a\"]}", Written(new WriteRow([1, null, "a"])));
        Assert.Equal("{\"row\":2,\"cells\":[]}", Written(new WriteRow([], Number: 2)));
        Assert.Equal("{\"row\":2,\"height\":30.5,\"cells\":[true]}", Written(new WriteRow([true], 2, 30.5)));
    }

    [Fact]
    public void Write_converts_each_cell_as_a_cell_value()
    {
        var row = new WriteRow([new DateOnly(2026, 12, 15), TimeSpan.FromSeconds(1), new CellError("#N/A")]);

        Assert.Equal("{\"cells\":[{\"date\":\"2026-12-15\"},{\"duration\":\"0:00:01.000\"},{\"error\":\"#N/A\"}]}", Written(row));
    }

    [Theory]
    [InlineData(double.NaN)]
    [InlineData(double.PositiveInfinity)]
    public void Write_throws_ArgumentException_for_a_height_JSON_cannot_write(double height)
    {
        var error = Assert.Throws<ArgumentException>(() => Written(new WriteRow([], Height: height)));

        Assert.Equal("a row height is NaN or an infinity, which JSON cannot write", error.Message);
    }

    [Fact]
    public void Write_writes_cells_as_null_when_the_Cells_of_the_WriteRow_is_null()
    {
        Assert.Equal("{\"cells\":null}", Written(new WriteRow(null!)));
    }

    [Fact]
    public void Cells_reads_the_cells_once_and_disposes_the_enumerator()
    {
        List<string> events = [];
        var written = JsonLine.Of(writer => RowJson.Cells(writer, Recorded(events, 1, 2)));

        Assert.Equal("[1,2]", written);
        Assert.Equal(["start", "end"], events);
    }

    [Fact]
    public void Cells_disposes_the_enumerator_when_a_cell_is_refused()
    {
        List<string> events = [];

        var error = Assert.Throws<ArgumentException>(() => JsonLine.Of(writer => RowJson.Cells(writer, Recorded(events, 1m, 2))));

        Assert.Equal(
            "a cell value is null, a string, a bool, an integer from sbyte to ulong, a double, a float, a DateOnly, a DateTime, a DateTimeOffset, a TimeOnly, a TimeSpan, a CellError or a JsonNode, not System.Decimal; convert a decimal with (double)",
            error.Message);
        Assert.Equal(["start", "end"], events);
    }

    private static string Written(WriteRow row) => JsonLine.Of(writer => RowJson.Write(writer, row));

    private static IEnumerable<object?> Recorded(List<string> events, params object[] cells)
    {
        events.Add("start");
        try
        {
            foreach (var cell in cells)
            {
                yield return cell;
            }
        }
        finally
        {
            events.Add("end");
        }
    }
}
