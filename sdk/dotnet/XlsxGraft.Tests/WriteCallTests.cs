using System.Text;

namespace XlsxGraft.Tests;

public sealed class WriteCallTests
{
    private const string Result =
        "{\"ok\":true,\"failOn\":\"error\",\"counts\":{\"error\":0,\"warn\":0,\"notice\":0},"
        + "\"carriedCounts\":{\"error\":0,\"warn\":0,\"notice\":0},\"error\":null,\"diagnostics\":[],"
        + "\"carriedDiagnostics\":[],\"stylesPart\":{\"cellFormats\":1,\"cellFormatsAdded\":0},"
        + "\"sheets\":[{\"name\":\"Sheet1\",\"added\":true,\"firstRow\":null,\"lastRow\":null,\"rowsOp\":null}]}";

    private static readonly Library Engine = Library.Open(Repo.EngineLibrary, _ => null);
    private static readonly WriteCall Call = new(Engine);
    private static readonly byte[] Options = "{\"policy\":null}"u8.ToArray();
    private static readonly byte[] Ops =
        "{\"op\":\"create\"}\n{\"op\":\"addSheet\",\"name\":\"Sheet1\"}\n{\"op\":\"save\",\"properties\":{\"created\":\"2026-12-15T00:00:00Z\"}}\n"u8.ToArray();

    [Fact]
    public void A_session_in_memory_lends_its_result_and_workbook_after_the_finish()
    {
        var handle = IntPtr.Zero;
        Assert.Equal(0, Call.Bytes([], Options, ref handle));
        Assert.Equal(0, Call.Send(handle, Ops));
        Assert.Equal((13, null), Call.Result(handle));
        Assert.Equal((13, null), Call.Workbook(handle));
        Assert.Equal(0, Call.Finish(handle));

        var (status, json) = Call.Result(handle);
        var (lent, workbook) = Call.Workbook(handle);

        Assert.Equal((0, 0), (status, lent));
        Assert.Equal(Result, Encoding.UTF8.GetString(json!));
        Assert.Equal("PK"u8.ToArray(), workbook![..2]);
        Assert.Equal(0, Call.Close(handle));
    }

    [Fact]
    public void A_session_over_paths_writes_a_file_and_has_no_workbook_to_lend()
    {
        var path = Path.Combine(Path.GetTempPath(), $"{Guid.NewGuid()}.xlsx");
        var handle = IntPtr.Zero;
        try
        {
            Assert.Equal(0, Call.Path(Encoding.UTF8.GetBytes(VerifyCallTests.Fixture("table.xlsx")), Encoding.UTF8.GetBytes(path), Options, ref handle));
            Assert.Equal(0, Call.Send(handle, "{\"op\":\"open\"}\n{\"op\":\"save\"}\n"u8));
            Assert.Equal(0, Call.Finish(handle));

            Assert.Equal((0, null), Call.Workbook(handle));
            Assert.Equal("PK"u8.ToArray(), File.ReadAllBytes(path)[..2]);
        }
        finally
        {
            Assert.Equal(0, Call.Close(handle));
            File.Delete(path);
        }
    }

    [Fact]
    public void Send_returns_WRITE_ENDED_for_the_chunk_that_stops_the_session_and_every_later_chunk()
    {
        var handle = IntPtr.Zero;
        Assert.Equal(0, Call.Bytes([], Options, ref handle));

        Assert.Equal(12, Call.Send(handle, "{\"op\":\"create\"}\n{\"op\":\"addSheet\"}\n"u8));
        Assert.Equal(12, Call.Send(handle, "{\"op\":\"save\"}\n"u8));
        Assert.Equal(0, Call.Finish(handle));

        Assert.Equal(0, Call.Close(handle));
    }

    [Fact]
    public void ErrorMessage_says_why_the_last_call_of_the_thread_failed_with_io()
    {
        var book = IntPtr.Zero;
        Assert.Equal(3, new Capi(Engine).BookOpenPath("/nowhere/book.xlsx"u8.ToArray(), ref book));

        Assert.Contains("/nowhere/book.xlsx", Call.ErrorMessage(), StringComparison.Ordinal);
    }
}
