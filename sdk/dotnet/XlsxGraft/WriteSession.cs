// What a Writer gives the caller's build function. It only passes lines to
// the session's handle (WriteHandle.cs): it has no way to close or save the
// session, which the writer does when build returns.

using System.Text.Json.Nodes;

namespace XlsxGraft;

/// <summary>
/// The session a <see cref="Writer"/> gives its <c>build</c> function, on
/// which <c>build</c> writes the session's ops. It is for use inside
/// <c>build</c> only: used after <c>build</c> returned, it throws
/// <see cref="ObjectDisposedException"/>.
/// </summary>
/// <remarks>
/// <para>
/// There is one method for each op but <c>create</c>, <c>open</c> and
/// <c>save</c>, which the writer sends itself. The <c>cell</c> op has two:
/// <see cref="Cell"/> and <see cref="StyleCell"/>. These methods return
/// nothing, and send nothing once the session has stopped. An optional argument
/// that is <see langword="null"/> is not sent; a required argument that is
/// <see langword="null"/> is sent as <c>null</c>. The keys of a
/// <see cref="JsonObject"/> argument are sent in camelCase, except those of
/// <see cref="RawOp"/>, which are sent unchanged. The SDK does not check the
/// content of a value: the engine ends the session at a value it does not
/// take. A call that throws <see cref="ArgumentException"/> also counts in the
/// call numbers that <see cref="WriteOutputStop.Call"/> reports.
/// </para>
/// </remarks>
public sealed partial class WriteSession
{
    private readonly WriteHandle handle;

    internal WriteSession(WriteHandle handle)
    {
        this.handle = handle;
    }

    /// <summary>
    /// Writes one op, with the op name and keys as the engine names them, as
    /// one line; the keys are not changed. The line is sent to the engine once
    /// 64 KiB of lines are held, when <see cref="Stopped"/> is called, or when
    /// <c>build</c> returns. A call that throws
    /// <see cref="ArgumentException"/> also counts in the call numbers that
    /// <see cref="WriteOutputStop.Call"/> reports.
    /// </summary>
    /// <param name="op">The op, such as <c>{"op":"addSheet","name":"Sheet1"}</c>.</param>
    /// <exception cref="ArgumentException">The op holds what JSON cannot write (NaN or an infinity, a string holding a lone surrogate, a <see cref="JsonValue"/> holding a value of a type that is not a JSON value, such as a <see cref="decimal"/>, the same key twice in a parsed object), or nests more than 1000 deep.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void RawOp(JsonObject op)
    {
        var number = handle.NextNumber();
        handle.Line(OpJson.Line(op, camel: false), number);
    }

    /// <summary>Sends the ops written so far to the engine, then returns whether the engine has ended the session.</summary>
    /// <remarks>
    /// The engine ends a session at its first op that is not valid or is
    /// refused. An op that build writes after that is not sent, and the
    /// <see cref="Result"/> of the writer's call says why. Calling this does
    /// not change that result.
    /// </remarks>
    /// <returns>Whether the engine has ended the session.</returns>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public bool Stopped() => handle.Stopped();
}
