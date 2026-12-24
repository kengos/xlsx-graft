// What the tests of a write session through Writer share: a WriteCall that
// records what the session sent to the engine and then makes the real call,
// and the check of the value of a result.

using System.Text;

namespace XlsxGraft.Tests;

/// <summary>The real write functions, each call recorded before it is made.</summary>
internal sealed class SpyCall : WriteCall
{
    internal SpyCall()
        : base(Library.Open(Repo.EngineLibrary, _ => null))
    {
    }

    /// <summary>The chunks sent, in order.</summary>
    internal List<string> Chunks { get; } = [];

    /// <summary>Which function made each handle: <c>path</c> or <c>bytes</c>.</summary>
    internal List<string> Made { get; } = [];

    /// <summary>The finish and close calls, in order.</summary>
    internal List<string> Events { get; } = [];

    /// <summary>A status to return from the call that makes the handle, without calling the engine.</summary>
    internal int? MakeStatus { get; init; }

    /// <summary>A status to return from the finish call, without calling the engine.</summary>
    internal int? FinishStatus { get; init; }

    /// <summary>Every line sent, without its line break.</summary>
    internal string[] Lines => string.Concat(Chunks).Split('\n', StringSplitOptions.RemoveEmptyEntries);

    internal override int Path(ReadOnlySpan<byte> input, byte[] output, byte[] options, ref IntPtr handle)
    {
        Made.Add("path");
        return MakeStatus ?? base.Path(input, output, options, ref handle);
    }

    internal override int Bytes(ReadOnlySpan<byte> data, byte[] options, ref IntPtr handle)
    {
        Made.Add("bytes");
        return MakeStatus ?? base.Bytes(data, options, ref handle);
    }

    internal override int Send(IntPtr handle, ReadOnlySpan<byte> chunk)
    {
        Chunks.Add(Encoding.UTF8.GetString(chunk));
        return base.Send(handle, chunk);
    }

    internal override int Finish(IntPtr handle)
    {
        Events.Add("finish");
        return FinishStatus ?? base.Finish(handle);
    }

    internal override int Close(IntPtr handle)
    {
        Events.Add("close");
        return base.Close(handle);
    }

    internal override string ErrorMessage() => MakeStatus is null ? base.ErrorMessage() : "no thread";
}

internal static class Written
{
    /// <summary>
    /// Checks every member of <paramref name="value"/>: the workbook is
    /// <paramref name="workbook"/>, and the value holds no sheet, styles part,
    /// carried diagnostic or stop.
    /// </summary>
    internal static void Check(WriteOutput? value, byte[]? workbook = null) =>
        Assert.Equivalent(new WriteOutput(workbook, [], null, [], null), value, strict: true);
}
