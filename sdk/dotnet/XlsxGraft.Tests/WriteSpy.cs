// What the tests of a write session through Writer share: a WriteCall that
// records what the session sent to the engine and then makes the real call.

using System.Text;
using System.Text.Json.Nodes;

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

    internal override string? ErrorDetail() => MakeStatus is null ? base.ErrorDetail() : "no thread, the whole of it";
}

/// <summary>Makes the <see cref="Writer"/> of a test.</summary>
internal static class Writers
{
    /// <summary>A writer with no policy whose write sessions call the engine through <paramref name="call"/>.</summary>
    internal static Writer With(WriteCall call) => With(call, null);

    /// <summary>A writer under <paramref name="policy"/> whose write sessions call the engine through <paramref name="call"/>.</summary>
    internal static Writer With(WriteCall call, JsonObject? policy) =>
        new(policy, new VerifyCall(Library.Open(Repo.EngineLibrary, _ => null)), call);
}
