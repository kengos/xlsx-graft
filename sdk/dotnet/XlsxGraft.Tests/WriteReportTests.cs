using System.Text;

namespace XlsxGraft.Tests;

public sealed class WriteReportTests
{
    private const string Warning =
        "{\"code\":\"c\",\"severity\":\"warn\",\"message\":\"m\",\"args\":{},\"location\":{},\"decidedBy\":null,\"fix\":null}";

    private static readonly byte[] Workbook = [1, 2];

    [Fact]
    public void An_ok_result_succeeds_with_its_diagnostics_and_a_value_holding_the_workbook()
    {
        var result = Call(0, "{\"ok\":true,\"error\":null,\"diagnostics\":[" + Warning + "]}");

        Assert.True(result.Success);
        Assert.Null(result.Error);
        Assert.Equal([new Diagnostic("c", "warn", "m")], result.Diagnostics);
        Written.Check(result.Value, Workbook);
    }

    [Fact]
    public void A_result_that_is_not_ok_fails_with_its_error_and_a_value_with_no_workbook()
    {
        var result = Call(0, "{\"ok\":false,\"error\":{\"code\":\"io\",\"message\":\"gone\"},\"diagnostics\":[]}");

        Assert.False(result.Success);
        Assert.Equal(new Diagnostic("io", "error", "gone"), result.Error);
        Assert.Empty(result.Diagnostics);
        Written.Check(result.Value);
    }

    [Fact]
    public void A_status_that_is_not_OK_fails_with_no_value()
    {
        var result = Call(2, null);

        Assert.False(result.Success);
        Assert.Equal(new Diagnostic("panic", "error", "the engine panicked; the call did not complete"), result.Error);
        Assert.Empty(result.Diagnostics);
        Assert.Null(result.Value);
    }

    [Fact]
    public void JSON_that_cannot_be_read_fails_with_diagnostics_unreadable_and_no_value()
    {
        var result = Call(0, "{}");

        Assert.False(result.Success);
        var error = result.Error!;
        // The rest of the message is the JSON reader's, so only the prefix is compared.
        const string Prefix = "the engine's result could not be read: ";
        Assert.Equal(
            new Diagnostic("diagnostics_unreadable", "error", Prefix),
            error with { Message = error.Message[..Prefix.Length] });
        Assert.Empty(result.Diagnostics);
        Assert.Null(result.Value);
    }

    [Fact]
    public void An_invalid_arg_throws_XlsxGraftException()
    {
        var error = Assert.Throws<XlsxGraftException>(() => Call(4, null));

        Assert.Equal("the engine refused a call this package built (status 4): a bug of the package", error.Message);
    }

    private static Result<WriteOutput> Call(int status, string? json) =>
        WriteReport.Call((status, json is null ? null : Encoding.UTF8.GetBytes(json), Workbook));
}
