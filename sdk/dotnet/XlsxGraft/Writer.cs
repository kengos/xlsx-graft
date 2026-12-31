// Writes workbooks through the C ABI: a session that creates a workbook or
// opens one, takes the ops the caller writes in a build function, and saves
// it, under the host's policy and the rules of the caller. A Writer holds only
// the WriteCall, the options JSON, whose policy the engine checked in the
// constructor, and the most bytes of a line of a row method's op; none of them
// changes after the constructor, so a Writer needs no lock.
// Writer.Refused.cs holds the overloads that make a build function returning a
// Task a compile error (CS0619).

using System.Text;
using System.Text.Json.Nodes;

namespace XlsxGraft;

/// <summary>
/// Writes workbooks under the host's policy (given to the constructor, and
/// checked there) and the rules of the caller (given to each call).
/// </summary>
/// <remarks>
/// <para>
/// Each call is one write session: it calls <c>build</c> with a
/// <see cref="WriteSession"/> on which <c>build</c> writes the ops. When
/// <c>build</c> returns (also from the middle of it with <c>return</c>), the
/// workbook is saved. When <c>build</c> throws, nothing is saved and the
/// call rethrows the same exception instance, not wrapped.
/// </para>
/// <para>
/// A synchronous lambda that calls an async function and returns without
/// awaiting it (<c>s =&gt; FillAsync(s).ConfigureAwait(false)</c>,
/// <c>s =&gt; { _ = FillAsync(s); }</c>, a lambda whose body is a call that
/// returns a <see cref="ValueTask"/>) is not detected: the workbook is saved
/// when the lambda returns, and a later call on the session throws
/// <see cref="ObjectDisposedException"/>.
/// </para>
/// <para>
/// A writer does not change once it is made, so one may be shared by any
/// number of threads, each making sessions of its own.
/// </para>
/// <para>
/// A string of a rule (<c>targets</c>, <c>bestEffort</c>,
/// <c>allowFunctions</c>, <c>allowParts</c>, <c>failOn</c>) that holds a lone
/// surrogate is sent with U+FFFD in its place, as <see cref="Verifier"/> does.
/// </para>
/// </remarks>
/// <example>
/// <code>
/// var writer = new XlsxGraft.Writer();
/// var result = writer.Create("out.xlsx", session =>
/// {
///     session.AddSheet("Sheet1");
///     session.Rows("Sheet1", [new object?[] { "a", 1 }]);
/// });
/// foreach (var d in result.Diagnostics)
/// {
///     Console.Error.WriteLine($"{d.Severity} {d.Code}: {d.Message}");
/// }
/// </code>
/// </example>
public sealed partial class Writer
{
    private readonly WriteCall call;

    // {"policy": <the policy the engine took, or null>} as UTF-8.
    private readonly byte[] options;

    // The most bytes of a line of a row method's op (WriteHandle.LineBytes).
    private readonly int lineBytes;

    /// <summary>Makes a writer for <paramref name="policy"/>, which the engine checks in this constructor.</summary>
    /// <param name="policy">
    /// The host's policy, as for <see cref="Verifier(JsonObject?, string?)"/>.
    /// The writer keeps the JSON of the policy at the time the constructor
    /// runs, so a later change to the <see cref="JsonObject"/> has no effect
    /// on it.
    /// </param>
    /// <param name="library">
    /// The engine library's path, used when <c>XLSX_GRAFT_LIBRARY</c> is not set.
    /// </param>
    /// <exception cref="PolicyInvalidException">The engine does not take the policy.</exception>
    /// <exception cref="ArgumentException">The policy holds a value JSON cannot write (<see cref="double.NaN"/>, a <see cref="Type"/>), or nests more than 1000 deep.</exception>
    /// <exception cref="LibraryNotFoundException">No engine library was found or loaded, or it lacks a function.</exception>
    public Writer(JsonObject? policy = null, string? library = null)
        : this(policy, library, Environment.GetEnvironmentVariable)
    {
    }

    internal Writer(JsonObject? policy, string? library, Func<string, string?> env)
        : this(policy, Library.Open(library, env))
    {
    }

    internal Writer(JsonObject? policy, Library library)
        : this(policy, new VerifyCall(library), new WriteCall(library))
    {
    }

    internal Writer(JsonObject? policy, VerifyCall verify, WriteCall call)
    {
        this.call = call;
        var policyJson = PolicyJson.Checked(verify, policy);
        options = Encoding.UTF8.GetBytes($"{{\"policy\":{policyJson}}}");
        lineBytes = WriteHandle.LineBytesWithin(PolicyJson.MaxOpsLineBytes(policyJson));
    }

    /// <summary>
    /// Creates a workbook from the engine's built-in blank one, calls
    /// <paramref name="build"/> to write the ops, and saves the workbook to
    /// the file at <paramref name="output"/>, which is replaced whole or not at
    /// all.
    /// </summary>
    /// <param name="output">The path of the file to write.</param>
    /// <param name="build">
    /// Writes the ops on the session it is given. It is called as a
    /// synchronous function: <c>Create</c> throws
    /// <see cref="ArgumentException"/> for an <c>async</c> lambda held as an
    /// <c>Action&lt;WriteSession&gt;</c>, and a call with one that returns a
    /// <see cref="Task"/> does not compile (CS0619).
    /// </param>
    /// <param name="default">
    /// The <c>default</c> of the <c>create</c> op (the font and the row height
    /// of the new workbook); its keys may be snake_case or camelCase.
    /// </param>
    /// <param name="created">The workbook's created date.</param>
    /// <param name="modified">The workbook's modified date.</param>
    /// <param name="targets">The versions the workbook must run in (<c>"excel &gt;= 2016"</c>); a problem with one is an error.</param>
    /// <param name="bestEffort">The versions the workbook should run in; a problem with one is a warning.</param>
    /// <param name="allowFunctions">Functions refused by default to let through (without an <c>_xlfn.</c> prefix).</param>
    /// <param name="allowParts">Kinds of part refused by default to let through.</param>
    /// <param name="failOn"><c>"warn"</c> to fail on a warning too.</param>
    /// <returns>
    /// A success when the engine's <c>ok</c> is true. A failure has no
    /// <see cref="Result.Error"/> when an op was not valid or the workbook did
    /// not verify: then no file is written and the diagnostics say why. The
    /// value is a <see cref="WriteOutput"/>, on a failure too. On a success its
    /// <see cref="WriteOutput.Sheets"/>, <see cref="WriteOutput.StylesPart"/>
    /// and <see cref="WriteOutput.CarriedDiagnostics"/> describe the workbook
    /// written. On a failure its <see cref="WriteOutput.Sheets"/> is empty, its
    /// <see cref="WriteOutput.StylesPart"/> is <see langword="null"/>, and its
    /// <see cref="WriteOutput.CarriedDiagnostics"/> is empty when the workbook
    /// written was not verified. Its <see cref="WriteOutput.Stop"/> is set only
    /// when the engine stopped the session at the send of an op a call of
    /// <paramref name="build"/> wrote, and says which call. The value is
    /// <see langword="null"/> only when the engine gave no result JSON that can
    /// be read (<c>xlsx_graft_write_finish</c>, <c>_result</c> or
    /// <c>_workbook</c> returned a status that is not OK, as on a panic of the
    /// session, or the JSON could not be read) or the session could not start.
    /// <paramref name="build"/> is not called when the session could not start
    /// (an <c>io</c> or <c>panic</c> error).
    /// </returns>
    /// <exception cref="ArgumentNullException"><paramref name="output"/> or <paramref name="build"/> is <see langword="null"/>.</exception>
    /// <exception cref="ArgumentException">
    /// <paramref name="build"/> is <c>async</c>, <paramref name="output"/> is
    /// not Unicode (a lone surrogate), a date is a <see cref="DateTime"/> of
    /// <see cref="DateTimeKind.Unspecified"/> or <c>default(WriteDate)</c>, or
    /// <paramref name="default"/>
    /// holds what JSON cannot write (NaN or an infinity, a string holding a
    /// lone surrogate, a <see cref="JsonValue"/> holding a value of a type that
    /// is not a JSON value, such as a <see cref="decimal"/>, the same key twice
    /// in a parsed object) or makes the <c>create</c> line nest more than 1000 deep
    /// (<paramref name="default"/> is written one level inside the line).
    /// </exception>
    /// <exception cref="XlsxGraftException">The engine refused a call this package built: a bug of the package.</exception>
    public Result<WriteOutput> Create(
        string output,
        Action<WriteSession> build,
        JsonObject? @default = null,
        WriteDate? created = null,
        WriteDate? modified = null,
        IEnumerable<string>? targets = null,
        IEnumerable<string>? bestEffort = null,
        IEnumerable<string>? allowFunctions = null,
        IEnumerable<string>? allowParts = null,
        string? failOn = null)
    {
        ArgumentNullException.ThrowIfNull(output);
        WriteBuild.Check(build);
        var target = PathBytes(output, nameof(output));
        var first = SessionLines.Create(@default, targets, bestEffort, allowFunctions, allowParts, failOn);
        var save = SessionLines.Save(created, modified);
        return Session(How.Path, [], target, first, save, build);
    }

    /// <summary>As <c>Create</c>, the workbook being returned in memory: the value's <see cref="WriteOutput.Workbook"/>.</summary>
    /// <param name="build">As for <c>Create</c>.</param>
    /// <param name="default">As for <c>Create</c>.</param>
    /// <param name="created">As for <c>Create</c>.</param>
    /// <param name="modified">As for <c>Create</c>.</param>
    /// <param name="targets">As for <c>Create</c>.</param>
    /// <param name="bestEffort">As for <c>Create</c>.</param>
    /// <param name="allowFunctions">As for <c>Create</c>.</param>
    /// <param name="allowParts">As for <c>Create</c>.</param>
    /// <param name="failOn">As for <c>Create</c>.</param>
    /// <returns>As for <c>Create</c>.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="build"/> is <see langword="null"/>.</exception>
    /// <exception cref="ArgumentException">
    /// <paramref name="build"/> is <c>async</c>, a date is a
    /// <see cref="DateTime"/> of <see cref="DateTimeKind.Unspecified"/> or
    /// <c>default(WriteDate)</c>, or <paramref name="default"/> is one
    /// <c>Create</c> refuses.
    /// </exception>
    /// <exception cref="XlsxGraftException">As for <c>Create</c>.</exception>
    public Result<WriteOutput> CreateBytes(
        Action<WriteSession> build,
        JsonObject? @default = null,
        WriteDate? created = null,
        WriteDate? modified = null,
        IEnumerable<string>? targets = null,
        IEnumerable<string>? bestEffort = null,
        IEnumerable<string>? allowFunctions = null,
        IEnumerable<string>? allowParts = null,
        string? failOn = null)
    {
        WriteBuild.Check(build);
        var first = SessionLines.Create(@default, targets, bestEffort, allowFunctions, allowParts, failOn);
        var save = SessionLines.Save(created, modified);
        return Session(How.Bytes, [], [], first, save, build);
    }

    /// <summary>
    /// Opens the workbook at <paramref name="input"/>, calls
    /// <paramref name="build"/> to write the ops, and saves the workbook to the
    /// file at <paramref name="output"/>. The workbook keeps its created date.
    /// </summary>
    /// <remarks>
    /// An input file that cannot be read is an <c>io</c>
    /// <see cref="Result.Error"/>, and <paramref name="build"/> is called,
    /// because the engine reads the input only after the session has started.
    /// </remarks>
    /// <param name="input">The path of the workbook to open.</param>
    /// <param name="output">The path of the file to write.</param>
    /// <param name="build">As for <c>Create</c>.</param>
    /// <param name="modified">The workbook's modified date.</param>
    /// <param name="targets">As for <c>Create</c>.</param>
    /// <param name="bestEffort">As for <c>Create</c>.</param>
    /// <param name="allowFunctions">As for <c>Create</c>.</param>
    /// <param name="allowParts">As for <c>Create</c>.</param>
    /// <param name="failOn">As for <c>Create</c>.</param>
    /// <returns>As for <c>Create</c>.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="input"/>, <paramref name="output"/> or <paramref name="build"/> is <see langword="null"/>.</exception>
    /// <exception cref="ArgumentException">
    /// <paramref name="build"/> is <c>async</c>, <paramref name="input"/> or
    /// <paramref name="output"/> is not Unicode (a lone surrogate), or
    /// <paramref name="modified"/> is a <see cref="DateTime"/> of
    /// <see cref="DateTimeKind.Unspecified"/> or <c>default(WriteDate)</c>.
    /// </exception>
    /// <exception cref="XlsxGraftException">As for <c>Create</c>.</exception>
    public Result<WriteOutput> Open(
        string input,
        string output,
        Action<WriteSession> build,
        WriteDate? modified = null,
        IEnumerable<string>? targets = null,
        IEnumerable<string>? bestEffort = null,
        IEnumerable<string>? allowFunctions = null,
        IEnumerable<string>? allowParts = null,
        string? failOn = null)
    {
        ArgumentNullException.ThrowIfNull(input);
        ArgumentNullException.ThrowIfNull(output);
        WriteBuild.Check(build);
        var source = PathBytes(input, nameof(input));
        var target = PathBytes(output, nameof(output));
        var first = SessionLines.Open(targets, bestEffort, allowFunctions, allowParts, failOn);
        var save = SessionLines.Save(null, modified);
        return Session(How.Path, source, target, first, save, build);
    }

    /// <summary>
    /// As <c>Open</c>, the workbook being the bytes of
    /// <paramref name="data"/>, which the engine copies before
    /// <paramref name="build"/> is called, and the workbook written being
    /// returned in memory, as <c>CreateBytes</c> does.
    /// </summary>
    /// <param name="data">The workbook's bytes.</param>
    /// <param name="build">As for <c>Create</c>.</param>
    /// <param name="modified">The workbook's modified date.</param>
    /// <param name="targets">As for <c>Create</c>.</param>
    /// <param name="bestEffort">As for <c>Create</c>.</param>
    /// <param name="allowFunctions">As for <c>Create</c>.</param>
    /// <param name="allowParts">As for <c>Create</c>.</param>
    /// <param name="failOn">As for <c>Create</c>.</param>
    /// <returns>As for <c>Create</c>.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="build"/> is <see langword="null"/>.</exception>
    /// <exception cref="ArgumentException">
    /// <paramref name="build"/> is <c>async</c>, or <paramref name="modified"/>
    /// is a <see cref="DateTime"/> of <see cref="DateTimeKind.Unspecified"/> or
    /// <c>default(WriteDate)</c>.
    /// </exception>
    /// <exception cref="XlsxGraftException">As for <c>Create</c>.</exception>
    public Result<WriteOutput> OpenBytes(
        ReadOnlySpan<byte> data,
        Action<WriteSession> build,
        WriteDate? modified = null,
        IEnumerable<string>? targets = null,
        IEnumerable<string>? bestEffort = null,
        IEnumerable<string>? allowFunctions = null,
        IEnumerable<string>? allowParts = null,
        string? failOn = null)
    {
        WriteBuild.Check(build);
        var first = SessionLines.Open(targets, bestEffort, allowFunctions, allowParts, failOn);
        var save = SessionLines.Save(null, modified);
        return Session(How.Bytes, data, [], first, save, build);
    }

    // The engine takes no path that UTF-8 cannot encode (one holding a lone
    // surrogate), and the output is a file to be written, so the package cannot
    // pass bytes in place of the path. Such an input path throws the same way,
    // as in the Ruby and Python SDKs, although the package could read that file
    // and pass its bytes.
    private static byte[] PathBytes(string path, string name) =>
        Capi.Utf8(path) ?? throw new ArgumentException("the path is not Unicode (it holds a lone surrogate), which the engine needs", name);

    // One write session: the handle is closed however the session ends, and a
    // close before the finish saves nothing.
    private Result<WriteOutput> Session(How how, ReadOnlySpan<byte> source, byte[] output, byte[] first, byte[] save, Action<WriteSession> build)
    {
        using var handle = new WriteHandle(call, first, lineBytes);
        var status = handle.Start(how, source, output, options);
        if (status != StatusDiagnostic.Ok)
        {
            return NotStarted(status);
        }

        build(new WriteSession(handle));
        var finished = handle.Finish(save);

        // Finish copied the bytes out, so the handle is closed before the result
        // is read. A call on the session from another thread after Finish was called
        // throws ObjectDisposedException.
        handle.Dispose();
        return WriteReport.Call(finished, handle.NumberAt, handle.FirstItemAt);
    }

    // The engine did not make the handle. The message of
    // xlsx_graft_error_message and its detail are read at once: the engine keeps
    // them per thread, and the next call on the same thread that fails replaces
    // them.
    private Result<WriteOutput> NotStarted(int status)
    {
        if (status == StatusDiagnostic.InvalidArg)
        {
            throw ReportErrors.Bug(status);
        }

        var io = status == StatusDiagnostic.IO;
        var message = io ? call.ErrorMessage() : null;
        var detail = io ? call.ErrorDetail() : null;
        return Result<WriteOutput>.Failure([], StatusDiagnostic.For(status, message, detail), value: null);
    }
}
