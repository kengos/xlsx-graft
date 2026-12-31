using System.Text.Json;

namespace XlsxGraft.Tests;

public sealed class ReportErrorsTests
{
    [Fact]
    public void Bug_is_an_XlsxGraftException_that_names_the_status()
    {
        var bug = ReportErrors.Bug(4);

        Assert.Equal("the engine refused a call this package built (status 4): a bug of the package", bug.Message);
    }

    [Fact]
    public void Unreadable_is_a_diagnostics_unreadable_error_that_holds_the_message_of_the_exception()
    {
        var diagnostic = ReportErrors.Unreadable(new KeyNotFoundException("ok"));

        Assert.Equal(new Diagnostic("diagnostics_unreadable", "error", "the engine's result could not be read: ok"), diagnostic);
    }

    [Fact]
    public void Error_is_null_for_a_JSON_null_and_the_diagnostic_of_an_error_object()
    {
        Assert.Null(ReportErrors.Error(JsonElement.Parse("null")));
        Assert.Equal(
            new Diagnostic("io", "error", "gone"),
            ReportErrors.Error(JsonElement.Parse("{\"code\":\"io\",\"message\":\"gone\",\"detail\":null}")));
    }
}
