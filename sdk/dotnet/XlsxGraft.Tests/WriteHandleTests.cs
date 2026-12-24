using System.Text;
using System.Text.Json.Nodes;

namespace XlsxGraft.Tests;

public sealed class WriteHandleTests
{
    private const string Create = "{\"op\":\"create\"}";

    private readonly StubCall call = new();

    [Fact]
    public void Lines_are_held_until_64_KiB_then_sent_in_one_chunk()
    {
        using var handle = Started();

        // The create line and its line break are 16 bytes: with a line of
        // 65,518 bytes and its line break, 65,535 bytes are held.
        handle.Line(Line('x', 65_518), null);
        Assert.Empty(call.Sent);

        handle.Line([], null);
        Assert.Equal([Create + "\n" + new string('x', 65_518) + "\n\n"], call.Sent);
    }

    [Fact]
    public void Stopped_sends_the_held_lines_first_and_sends_nothing_when_none_are_held()
    {
        using var handle = Started();
        handle.Line("{\"a\":1}"u8.ToArray(), 0);

        Assert.False(handle.Stopped());
        Assert.False(handle.Stopped());

        Assert.Equal([Create + "\n{\"a\":1}\n"], call.Sent);
    }

    [Theory]
    [InlineData(12)]
    [InlineData(2)]
    [InlineData(1)]
    public void No_line_is_sent_after_a_send_that_is_not_OK(int status)
    {
        using var handle = Started();
        call.SendStatus = status;

        Assert.True(handle.Stopped());
        handle.Line(Line('x', 70_000), 0);
        Assert.True(handle.Stopped());

        Assert.Equal([Create + "\n"], call.Sent);
    }

    [Fact]
    public void NumberAt_gives_the_call_numbers_of_the_lines_of_the_chunk_the_engine_stopped_at()
    {
        using var handle = Started();
        handle.Line("{}"u8.ToArray(), 0);
        Assert.False(handle.Stopped());
        handle.Line("{}"u8.ToArray(), 1);
        handle.Line("{}"u8.ToArray(), 2);
        Assert.Null(handle.NumberAt(3));

        call.SendStatus = 12;
        Assert.True(handle.Stopped());

        Assert.Equal([null, null, null, 1, 2, null], Enumerable.Range(0, 6).Select(handle.NumberAt));
    }

    [Fact]
    public void NumberAt_is_null_for_the_create_line()
    {
        using var handle = Started();
        handle.Line("{}"u8.ToArray(), 0);
        call.SendStatus = 12;
        Assert.True(handle.Stopped());

        Assert.Equal([null, null, 0, null], Enumerable.Range(0, 4).Select(handle.NumberAt));
    }

    [Fact]
    public void Only_the_call_numbers_of_the_chunk_the_engine_ended_at_are_kept()
    {
        using var handle = Started();
        for (var number = 0; number < 100; number++)
        {
            handle.Line(Line('x', 40_000), number);
        }

        call.SendStatus = 12;
        handle.Line(Line('x', 40_000), 100);
        handle.Line(Line('x', 40_000), 101);

        Assert.Equal(51, call.Sent.Count);
        Assert.All(call.Sent.Skip(1), chunk => Assert.Equal(80_002, chunk.Length));
        // The create line and the lines of the calls 0 to 99 are the lines 1 to 101.
        Assert.Equal([null, 100, 101, null], Enumerable.Range(101, 4).Select(handle.NumberAt));
        Assert.Null(handle.NumberAt(2));
    }

    [Theory]
    [InlineData(null, 65_536)]
    [InlineData(0L, 0)]
    [InlineData(1000L, 1000)]
    [InlineData(65_535L, 65_535)]
    [InlineData(65_536L, 65_536)]
    [InlineData(65_537L, 65_536)]
    [InlineData(1_099_511_627_776L, 65_536)]
    public void LineBytesWithin_is_the_smaller_of_64_KiB_and_the_maximum(long? maximum, int expected)
    {
        Assert.Equal(expected, WriteHandle.LineBytesWithin(maximum));
    }

    [Fact]
    public void LineBytes_is_64_KiB_when_not_given_and_the_value_given()
    {
        using var handle = Started();
        using var given = new WriteHandle(call, [], 1000);

        Assert.Equal((65_536, 1000), (handle.LineBytes, given.LineBytes));
    }

    [Fact]
    public void FirstItemAt_gives_the_first_elements_of_the_row_lines_of_the_chunk_the_engine_stopped_at()
    {
        using var handle = Started();
        handle.Line("{}"u8.ToArray(), 0, 7);
        Assert.False(handle.Stopped());
        handle.Line("{}"u8.ToArray(), 1);
        handle.Line("{}"u8.ToArray(), 2, 0);
        handle.Line("{}"u8.ToArray(), 2, 3916);
        Assert.Null(handle.FirstItemAt(4));

        call.SendStatus = 12;
        Assert.True(handle.Stopped());

        // Line 1 is the create line and line 2 was sent before the engine stopped.
        Assert.Equal([null, null, null, null, 0, 3916, null], Enumerable.Range(0, 7).Select(handle.FirstItemAt));
    }

    [Fact]
    public void NextNumber_counts_from_zero()
    {
        using var handle = Started();

        Assert.Equal([0, 1, 2], new[] { handle.NextNumber(), handle.NextNumber(), handle.NextNumber() });
    }

    [Fact]
    public void A_closed_handle_throws_ObjectDisposedException()
    {
        var handle = Started();
        handle.Dispose();

        Action[] calls =
        [
            () => handle.NextNumber(),
            () => handle.Line([], null),
            () => handle.Stopped(),
            () => handle.Finish([]),
        ];

        Assert.All(calls, AssertEnded);
        Assert.Empty(call.Sent);
    }

    [Fact]
    public void Line_Stopped_and_NextNumber_after_Finish_throw_ObjectDisposedException_and_send_nothing()
    {
        using var handle = Started();
        handle.Finish("{\"op\":\"save\"}"u8.ToArray());

        Action[] calls =
        [
            () => handle.Line(Line('x', 70_000), 0),
            () => handle.Stopped(),
            () => handle.NextNumber(),
        ];

        Assert.All(calls, AssertEnded);
        Assert.Equal([Create + "\n{\"op\":\"save\"}\n"], call.Sent);
    }

    [Fact]
    public void A_RawOp_that_throws_ArgumentException_counts_as_a_call()
    {
        using var handle = Started();
        var session = new WriteSession(handle);
        Assert.Throws<ArgumentException>(() => session.RawOp(new JsonObject { ["v"] = double.NaN }));
        session.RawOp(new JsonObject { ["op"] = "addSheet" });

        call.SendStatus = 12;
        Assert.True(session.Stopped());

        // Line 2 is the line of the second RawOp, the call number 1.
        Assert.Equal(1, handle.NumberAt(2));
    }

    [Theory]
    [InlineData(2)]
    [InlineData(3)]
    [InlineData(4)]
    public void Dispose_does_not_call_close_after_a_start_that_is_not_OK(int status)
    {
        call.MakeStatus = status;
        var handle = new WriteHandle(call, Encoding.UTF8.GetBytes(Create));

        Assert.Equal(status, handle.Start(How.Path, "in"u8, "out"u8.ToArray(), []));
        handle.Dispose();

        Assert.Empty(call.Closed);
    }

    [Theory]
    [InlineData(How.Path, "path")]
    [InlineData(How.Bytes, "bytes")]
    public void Start_calls_write_path_or_write_bytes_as_How_names(object how, string made)
    {
        var handle = new WriteHandle(call, Encoding.UTF8.GetBytes(Create));

        Assert.Equal(0, handle.Start((How)how, [], [], []));
        handle.Dispose();

        Assert.Equal([made], call.Made);
        Assert.Equal([StubCall.Address], call.Closed);
    }

    [Fact]
    public void Finish_sends_the_save_line_with_what_is_held_and_returns_the_result_and_the_workbook()
    {
        using var handle = Started();
        call.LentWorkbook = "PK"u8.ToArray();
        handle.Line("{\"a\":1}"u8.ToArray(), 0);

        var (status, json, workbook) = handle.Finish("{\"op\":\"save\"}"u8.ToArray());

        Assert.Equal(0, status);
        Assert.Equal("{}"u8.ToArray(), json);
        Assert.Equal("PK"u8.ToArray(), workbook);
        Assert.Equal([Create + "\n{\"a\":1}\n{\"op\":\"save\"}\n"], call.Sent);
    }

    [Fact]
    public void Finish_sends_no_save_line_to_a_session_the_engine_ended()
    {
        using var handle = Started();
        call.SendStatus = 12;
        Assert.True(handle.Stopped());

        var (status, _, _) = handle.Finish("{\"op\":\"save\"}"u8.ToArray());

        Assert.Equal(0, status);
        Assert.Equal([Create + "\n"], call.Sent);
    }

    [Theory]
    [InlineData(2, 0, 0, 2)]
    [InlineData(0, 13, 0, 13)]
    [InlineData(0, 0, 1, 1)]
    public void Finish_returns_the_status_and_no_JSON_or_workbook_for_the_first_call_that_is_not_OK(int finish, int result, int workbook, int expected)
    {
        using var handle = Started();
        (call.FinishStatus, call.ResultStatus, call.WorkbookStatus) = (finish, result, workbook);

        Assert.Equal((expected, null, null), handle.Finish([]));
    }

    [Fact]
    public void A_second_dispose_does_not_close_the_handle_again()
    {
        var handle = Started();

        handle.Dispose();
        handle.Dispose();

        Assert.Equal([StubCall.Address], call.Closed);
    }

    private static void AssertEnded(Action one)
    {
        var error = Assert.Throws<ObjectDisposedException>(one);
        Assert.Equal("WriteSession", error.ObjectName);
        Assert.Equal(
            "the write session has ended; check whether build called an async function without awaiting it"
                + "\nObject name: 'WriteSession'.",
            error.Message);
    }

    private static byte[] Line(char filler, int length) => Encoding.UTF8.GetBytes(new string(filler, length));

    private WriteHandle Started()
    {
        var handle = new WriteHandle(call, Encoding.UTF8.GetBytes(Create));
        Assert.Equal(0, handle.Start(How.Bytes, [], [], []));
        return handle;
    }

    // Calls no function of the engine's: each method records the call and
    // returns the status the test set.
    private sealed class StubCall : WriteCall
    {
        internal static readonly IntPtr Address = 77;

        internal StubCall()
            : base(Library.Open(Repo.EngineLibrary, _ => null))
        {
        }

        internal List<string> Made { get; } = [];

        internal List<string> Sent { get; } = [];

        internal List<IntPtr> Closed { get; } = [];

        internal int MakeStatus { get; set; }

        internal int SendStatus { get; set; }

        internal int FinishStatus { get; set; }

        internal int ResultStatus { get; set; }

        internal int WorkbookStatus { get; set; }

        internal byte[]? LentWorkbook { get; set; }

        internal override int Path(ReadOnlySpan<byte> input, byte[] output, byte[] options, ref IntPtr handle) => Make("path", ref handle);

        internal override int Bytes(ReadOnlySpan<byte> data, byte[] options, ref IntPtr handle) => Make("bytes", ref handle);

        internal override int Send(IntPtr handle, ReadOnlySpan<byte> chunk)
        {
            Sent.Add(Encoding.UTF8.GetString(chunk));
            return SendStatus;
        }

        internal override int Finish(IntPtr handle) => FinishStatus;

        internal override (int Status, byte[]? Json) Result(IntPtr handle) => (ResultStatus, ResultStatus == 0 ? "{}"u8.ToArray() : null);

        internal override (int Status, byte[]? Workbook) Workbook(IntPtr handle) => (WorkbookStatus, LentWorkbook);

        internal override int Close(IntPtr handle)
        {
            Closed.Add(handle);
            return 0;
        }

        // Writes the handle whatever status the test set, so that a test can see
        // that the SDK empties the slot for a status that is not OK.
        private int Make(string how, ref IntPtr handle)
        {
            Made.Add(how);
            handle = Address;
            return MakeStatus;
        }
    }
}
