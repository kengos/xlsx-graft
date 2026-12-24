// The overloads of Writer's four session methods that take a build function
// returning a Task. Writer does not await build, so without them an async
// lambda would bind to the overload that takes an Action<WriteSession> (as an
// async void lambda), and the workbook would be saved before the lambda ends.
// Each is marked so that a call to it does not compile (CS0619).

using System.ComponentModel;
using System.Text.Json.Nodes;

namespace XlsxGraft;

public sealed partial class Writer
{
    private const string Message =
        "Writer does not await build: do the awaiting before the session and pass a synchronous Action<WriteSession>. "
        + "A synchronous lambda that always throws needs a cast: (Action<WriteSession>)(s => throw ...).";

    /// <summary>A compile error: <c>build</c> returns a <see cref="Task"/>, which <c>Create</c> does not await.</summary>
    /// <returns>Nothing: it always throws.</returns>
    /// <exception cref="ArgumentException">Always, when called by reflection.</exception>
    [Obsolete(Message, error: true)]
    [EditorBrowsable(EditorBrowsableState.Never)]
    public Result<WriteOutput> Create(
        string output,
        Func<WriteSession, Task> build,
        JsonObject? @default = null,
        WriteDate? created = null,
        WriteDate? modified = null,
        IEnumerable<string>? targets = null,
        IEnumerable<string>? bestEffort = null,
        IEnumerable<string>? allowFunctions = null,
        IEnumerable<string>? allowParts = null,
        string? failOn = null) =>
        throw new ArgumentException(Message, nameof(build));

    /// <summary>A compile error: <c>build</c> returns a <see cref="Task"/>, which <c>CreateBytes</c> does not await.</summary>
    /// <returns>Nothing: it always throws.</returns>
    /// <exception cref="ArgumentException">Always, when called by reflection.</exception>
    [Obsolete(Message, error: true)]
    [EditorBrowsable(EditorBrowsableState.Never)]
    public Result<WriteOutput> CreateBytes(
        Func<WriteSession, Task> build,
        JsonObject? @default = null,
        WriteDate? created = null,
        WriteDate? modified = null,
        IEnumerable<string>? targets = null,
        IEnumerable<string>? bestEffort = null,
        IEnumerable<string>? allowFunctions = null,
        IEnumerable<string>? allowParts = null,
        string? failOn = null) =>
        throw new ArgumentException(Message, nameof(build));

    /// <summary>A compile error: <c>build</c> returns a <see cref="Task"/>, which <c>Open</c> does not await.</summary>
    /// <returns>Nothing: it always throws.</returns>
    /// <exception cref="ArgumentException">Always, when called by reflection.</exception>
    [Obsolete(Message, error: true)]
    [EditorBrowsable(EditorBrowsableState.Never)]
    public Result<WriteOutput> Open(
        string input,
        string output,
        Func<WriteSession, Task> build,
        WriteDate? modified = null,
        IEnumerable<string>? targets = null,
        IEnumerable<string>? bestEffort = null,
        IEnumerable<string>? allowFunctions = null,
        IEnumerable<string>? allowParts = null,
        string? failOn = null) =>
        throw new ArgumentException(Message, nameof(build));

    /// <summary>A compile error: <c>build</c> returns a <see cref="Task"/>, which <c>OpenBytes</c> does not await.</summary>
    /// <returns>Nothing: it always throws.</returns>
    /// <exception cref="ArgumentException">Always, when called by reflection.</exception>
    [Obsolete(Message, error: true)]
    [EditorBrowsable(EditorBrowsableState.Never)]
    public Result<WriteOutput> OpenBytes(
        ReadOnlySpan<byte> data,
        Func<WriteSession, Task> build,
        WriteDate? modified = null,
        IEnumerable<string>? targets = null,
        IEnumerable<string>? bestEffort = null,
        IEnumerable<string>? allowFunctions = null,
        IEnumerable<string>? allowParts = null,
        string? failOn = null) =>
        throw new ArgumentException(Message, nameof(build));
}
