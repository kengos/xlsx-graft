namespace XlsxGraft.Tests;

public sealed class WriteOutputTests
{
    [Fact]
    public void The_values_of_a_write_output_are_equal_when_every_member_is()
    {
        var sheet = new WriteOutputSheet("Sheet1", true, 1, 2, "rows");
        var styles = new WriteOutputStylesPart(3, 1);
        var stop = new WriteOutputStop(0, null);

        Assert.Equal(new WriteOutputSheet("Sheet1", true, 1, 2, "rows"), sheet);
        Assert.Equal(("Sheet1", true, 1, 2, "rows"), (sheet.Name, sheet.Added, sheet.FirstRow, sheet.LastRow, sheet.RowsOp));
        Assert.Equal((3, 1), (styles.CellFormats, styles.CellFormatsAdded));
        Assert.Equal((0, null), (stop.Call, stop.Item));

        // The arrays and lists are compared by reference, so each pair shares them.
        byte[] workbook = [1];
        IReadOnlyList<WriteOutputSheet> sheets = [sheet];
        IReadOnlyList<Diagnostic> carried = [];
        Assert.True(new WriteOutput(workbook, sheets, styles, carried, stop).Equals(new WriteOutput(workbook, sheets, styles, carried, stop)));
        Assert.True(new WriteOutput(null, sheets, null, carried, null).Equals(new WriteOutput(null, sheets, null, carried, null)));
    }
}
