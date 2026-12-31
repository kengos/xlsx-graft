namespace XlsxGraft.Tests;

public sealed class WriteOutputTests
{
    [Fact]
    public void ToString_shows_the_workbook_as_its_length_and_the_elements_of_the_lists()
    {
        var output = new WriteOutput(
            [1, 2],
            [new WriteOutputSheet("Sheet1", true, 1, 2, null), new WriteOutputSheet("Data", false, null, null, "appendRows")],
            new WriteOutputStylesPart(3, 1),
            [new Diagnostic("c", "warn", "m"), new Diagnostic("d", "warn", "n")],
            new WriteOutputStop(1, null));

        Assert.Equal(
            "WriteOutput { Workbook = <2 bytes>, "
                + "Sheets = [WriteOutputSheet { Name = Sheet1, Added = True, FirstRow = 1, LastRow = 2, RowsOp =  }, "
                + "WriteOutputSheet { Name = Data, Added = False, FirstRow = , LastRow = , RowsOp = appendRows }], "
                + "StylesPart = WriteOutputStylesPart { CellFormats = 3, CellFormatsAdded = 1 }, "
                + "CarriedDiagnostics = [Diagnostic { Code = c, Severity = warn, Message = m, Detail = , Args = {}, Location = {}, DecidedBy = , Fix =  }, "
                + "Diagnostic { Code = d, Severity = warn, Message = n, Detail = , Args = {}, Location = {}, DecidedBy = , Fix =  }], "
                + "Stop = WriteOutputStop { Call = 1, Item =  } }",
            output.ToString());
    }

    [Fact]
    public void ToString_shows_nothing_after_the_equals_sign_of_a_null_member()
    {
        var output = new WriteOutput(null, [], null, [], null);

        Assert.Equal("WriteOutput { Workbook = , Sheets = [], StylesPart = , CarriedDiagnostics = [], Stop =  }", output.ToString());
    }

    [Fact]
    public void Two_outputs_are_equal_with_the_same_hash_code_when_their_bytes_and_elements_are()
    {
        Assert.Equal(Full(), Full());
        Assert.Equal(Full().GetHashCode(), Full().GetHashCode());

        var empty = new WriteOutput(null, [], null, [], null);
        Assert.Equal(new WriteOutput(null, [], null, [], null), empty);
        Assert.Equal(new WriteOutput(null, [], null, [], null).GetHashCode(), empty.GetHashCode());
    }

    [Fact]
    public void Two_outputs_are_not_equal_when_one_member_differs()
    {
        WriteOutput[] others =
        [
            Full() with { Workbook = [1, 3] },
            Full() with { Workbook = null },
            Full() with { Sheets = [new WriteOutputSheet("Sheet2", true, 1, 2, null)] },
            Full() with { StylesPart = new WriteOutputStylesPart(3, 2) },
            Full() with { CarriedDiagnostics = [new Diagnostic("c", "warn", "n")] },
            Full() with { Stop = new WriteOutputStop(1, null) },
        ];

        Assert.All(others, other =>
        {
            Assert.NotEqual(Full(), other);
            Assert.NotEqual(other, Full());
        });
        Assert.False(Full().Equals((WriteOutput?)null));

        // An empty workbook is not equal to no workbook.
        var emptyWorkbook = Full() with { Workbook = [] };
        var noWorkbook = Full() with { Workbook = null };
        Assert.NotEqual(emptyWorkbook, noWorkbook);
        Assert.NotEqual(noWorkbook, emptyWorkbook);
    }

    // A new output each call, so that no array or list is shared between two outputs this method returns.
    private static WriteOutput Full() =>
        new(
            [1, 2],
            [new WriteOutputSheet("Sheet1", true, 1, 2, null)],
            new WriteOutputStylesPart(3, 1),
            [new Diagnostic("c", "warn", "m")],
            new WriteOutputStop(0, null));
}
