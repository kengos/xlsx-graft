// One write session's handle. The handle holds the lines of the session until
// 64 KiB are held, sends them to the engine in one chunk, and records whether
// the engine has ended the session. The handle keeps the number of the call
// that wrote each line it holds; after the engine ended the session, the handle
// keeps only the call numbers of the lines of the chunk in which the engine
// ended it. So the memory the handle uses does not grow with the number of
// lines sent.
//
// Every method that calls the library or changes what the handle holds runs
// under the handle's own lock, since the library takes one call at a time on a
// handle. As in Book.cs, there is no finalizer: Writer disposes of the handle.

using System.Buffers;

namespace XlsxGraft;

/// <summary>Which C ABI function makes a write handle.</summary>
internal enum How
{
    /// <summary><c>xlsx_graft_write_path</c>: the session writes a file.</summary>
    Path,

    /// <summary><c>xlsx_graft_write_bytes</c>: the session writes a workbook in memory.</summary>
    Bytes,
}

internal sealed class WriteHandle : IDisposable
{
    private const int ChunkBytes = 64 << 10;

    private readonly WriteCall call;
    private readonly Lock gate = new();

    // The slot the library writes the handle into.
    private IntPtr handle;

    // The lines not sent yet, and the number of the call that wrote each.
    private ArrayBufferWriter<byte> held = new();
    private List<int?> numbers = [];

    // How many lines the engine took, the create or open line included.
    private int sent;

    // The call numbers of the lines of the chunk the engine ended the session
    // in, and the line number (from 1) of the chunk's first line.
    private List<int?> endedNumbers = [];
    private int endedFrom;

    private bool stopped;
    private bool finished;
    private bool closed;
    private int calls;

    /// <summary>Holds <paramref name="first"/>, the <c>create</c> or <c>open</c> line, which no call of build wrote.</summary>
    internal WriteHandle(WriteCall call, byte[] first)
    {
        this.call = call;
        Hold(first, null);
    }

    /// <summary>
    /// Makes the library's handle and returns the status. The handle is kept
    /// only for OK: engine/capi/include/xlsx_graft.h says only OK writes it,
    /// and the SDK does not rely on that but empties the slot for any other status.
    /// </summary>
    /// <param name="how">Which function makes the handle.</param>
    /// <param name="source">The input's path (<see cref="How.Path"/>) or bytes (<see cref="How.Bytes"/>); empty for none.</param>
    /// <param name="output">The output file's path; not used for <see cref="How.Bytes"/>.</param>
    /// <param name="options">The options JSON.</param>
    internal int Start(How how, ReadOnlySpan<byte> source, byte[] output, byte[] options)
    {
        lock (gate)
        {
            var status = how == How.Path
                ? call.Path(source, output, options, ref handle)
                : call.Bytes(source, options, ref handle);
            if (status != StatusDiagnostic.Ok)
            {
                handle = IntPtr.Zero;
            }

            return status;
        }
    }

    /// <summary>The number of the next call of build's op methods, counted from 0; each call of this method counts one call.</summary>
    /// <exception cref="ObjectDisposedException">The handle is closed, or <see cref="Finish"/> was called.</exception>
    internal int NextNumber()
    {
        lock (gate)
        {
            CheckOpen();
            return calls++;
        }
    }

    /// <summary>
    /// Holds a line, and sends the lines held when they are 64 KiB or more.
    /// Does nothing when the engine has ended the session.
    /// </summary>
    /// <param name="json">The line, without a line break.</param>
    /// <param name="number">The number of the call that wrote it.</param>
    /// <exception cref="ObjectDisposedException">The handle is closed, or <see cref="Finish"/> was called.</exception>
    internal void Line(byte[] json, int? number)
    {
        lock (gate)
        {
            CheckOpen();
            if (stopped)
            {
                return;
            }

            Hold(json, number);
            if (held.WrittenCount >= ChunkBytes)
            {
                Flush();
            }
        }
    }

    /// <summary>Whether the engine has ended the session; sends the lines held first.</summary>
    /// <exception cref="ObjectDisposedException">The handle is closed, or <see cref="Finish"/> was called.</exception>
    internal bool Stopped()
    {
        lock (gate)
        {
            CheckOpen();
            Flush();
            return stopped;
        }
    }

    /// <summary>
    /// The number of the call that wrote <paramref name="line"/>, a line number
    /// an engine's diagnostic gives (from 1), when it is a line of the chunk
    /// the engine ended the session in and a call wrote it; else
    /// <see langword="null"/>.
    /// </summary>
    internal int? NumberAt(int line)
    {
        // endedNumbers and endedFrom are read without the lock: only the thread
        // that called Finish reads them, after Finish returned.
        var index = line - endedFrom;
        return index >= 0 && index < endedNumbers.Count ? endedNumbers[index] : null;
    }

    /// <summary>
    /// Sends the <c>save</c> line and what is held, then calls
    /// <c>xlsx_graft_write_finish</c>, which ends the session's ops; the engine
    /// saves and verifies the workbook in that call. A session the engine ended
    /// before gets no <c>save</c> line.
    /// </summary>
    /// <returns>
    /// The status, the result's JSON and the workbook (<see langword="null"/>
    /// for a session that wrote a file); or the status of the first call that
    /// was not OK and two <see langword="null"/>s.
    /// </returns>
    /// <exception cref="ObjectDisposedException">The handle is closed, or <see cref="Finish"/> was called.</exception>
    internal (int Status, byte[]? Json, byte[]? Workbook) Finish(byte[] save)
    {
        lock (gate)
        {
            CheckOpen();
            finished = true;
            if (!stopped)
            {
                Hold(save, null);
            }

            Flush();
            var status = call.Finish(handle);
            if (status != StatusDiagnostic.Ok)
            {
                return (status, null, null);
            }

            (status, var json) = call.Result(handle);
            if (status != StatusDiagnostic.Ok)
            {
                return (status, null, null);
            }

            (status, var workbook) = call.Workbook(handle);
            return status == StatusDiagnostic.Ok ? (status, json, workbook) : (status, null, null);
        }
    }

    /// <summary>
    /// Closes the handle; one closed before <see cref="Finish"/> saves nothing.
    /// A second call does nothing.
    /// </summary>
    public void Dispose()
    {
        lock (gate)
        {
            if (closed)
            {
                return;
            }

            closed = true;

            // The slot is emptied before the call, so an exception leaves the
            // handle unclosed at worst and never closes it twice.
            var open = handle;
            handle = IntPtr.Zero;
            if (open != IntPtr.Zero)
            {
                _ = call.Close(open);
            }
        }
    }

    private void CheckOpen()
    {
        if (closed || finished)
        {
            throw new ObjectDisposedException(
                nameof(WriteSession),
                "the write session has ended; check whether build called an async function without awaiting it");
        }
    }

    private void Hold(byte[] json, int? number)
    {
        held.Write(json);
        held.Write("\n"u8);
        numbers.Add(number);
    }

    // Sends the lines held, if any. A status that is not OK (WRITE_ENDED, PANIC
    // or NULL_ARG) means no more is sent.
    private void Flush()
    {
        if (held.WrittenCount == 0)
        {
            return;
        }

        if (call.Send(handle, held.WrittenSpan) == StatusDiagnostic.Ok)
        {
            sent += numbers.Count;
        }
        else
        {
            stopped = true;
            endedNumbers = numbers;
            endedFrom = sent + 1;
        }

        // A new buffer of held lines and a new list of their call numbers are
        // made, so that the memory of a long line is not kept.
        held = new();
        numbers = [];
    }
}
