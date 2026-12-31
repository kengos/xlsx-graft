// The C ABI's write functions (engine/capi/include/xlsx_graft.h, § WRITE),
// called through unmanaged function pointers that spell out every argument.
// Each method makes one call. A handle is written through a `ref` into a slot
// the caller owns, and NULL is IntPtr.Zero. What the handle lends (the
// result's JSON, the workbook) is copied out before the method returns.
//
// A write handle takes one call at a time: the caller never calls on one from
// two threads at once (WriteHandle holds a lock for that). A WriteCall holds
// only the function pointers and does not change after it is made, so any
// thread may use one. The methods are virtual so that a test can record the
// calls, or make one return a status that no op makes the engine return.

namespace XlsxGraft;

/// <summary>The write functions of one engine library.</summary>
internal unsafe class WriteCall
{
    private readonly delegate* unmanaged[Cdecl]<byte*, nuint, byte*, nuint, byte*, nuint, IntPtr*, int> writePath;
    private readonly delegate* unmanaged[Cdecl]<byte*, nuint, byte*, nuint, IntPtr*, int> writeBytes;
    private readonly delegate* unmanaged[Cdecl]<IntPtr, byte*, nuint, int> writeSend;
    private readonly delegate* unmanaged[Cdecl]<IntPtr, int> writeFinish;
    private readonly delegate* unmanaged[Cdecl]<IntPtr, byte**, nuint*, int> writeResult;
    private readonly delegate* unmanaged[Cdecl]<IntPtr, byte**, nuint*, int> writeWorkbook;
    private readonly delegate* unmanaged[Cdecl]<IntPtr, int> writeClose;
    private readonly delegate* unmanaged[Cdecl]<byte**, nuint*, int> errorMessage;
    private readonly delegate* unmanaged[Cdecl]<byte**, nuint*, int> errorDetail;

    /// <summary>The functions <paramref name="library"/> exports.</summary>
    /// <exception cref="LibraryNotFoundException">The library lacks one of them.</exception>
    internal WriteCall(Library library)
    {
        writePath = (delegate* unmanaged[Cdecl]<byte*, nuint, byte*, nuint, byte*, nuint, IntPtr*, int>)library.Export("xlsx_graft_write_path");
        writeBytes = (delegate* unmanaged[Cdecl]<byte*, nuint, byte*, nuint, IntPtr*, int>)library.Export("xlsx_graft_write_bytes");
        writeSend = (delegate* unmanaged[Cdecl]<IntPtr, byte*, nuint, int>)library.Export("xlsx_graft_write_send");
        writeFinish = (delegate* unmanaged[Cdecl]<IntPtr, int>)library.Export("xlsx_graft_write_finish");
        writeResult = (delegate* unmanaged[Cdecl]<IntPtr, byte**, nuint*, int>)library.Export("xlsx_graft_write_result");
        writeWorkbook = (delegate* unmanaged[Cdecl]<IntPtr, byte**, nuint*, int>)library.Export("xlsx_graft_write_workbook");
        writeClose = (delegate* unmanaged[Cdecl]<IntPtr, int>)library.Export("xlsx_graft_write_close");
        errorMessage = (delegate* unmanaged[Cdecl]<byte**, nuint*, int>)library.Export("xlsx_graft_error_message");
        errorDetail = (delegate* unmanaged[Cdecl]<byte**, nuint*, int>)library.Export("xlsx_graft_error_detail");
    }

    /// <summary>Starts a session that writes a file, and writes its handle into <paramref name="handle"/>.</summary>
    /// <param name="input">The input workbook's path as UTF-8; empty for none.</param>
    /// <param name="output">The output file's path as UTF-8.</param>
    /// <param name="options">The options JSON, <c>{"policy": ...}</c>.</param>
    /// <param name="handle">The slot for the handle, meaningful only when the status is OK.</param>
    internal virtual int Path(ReadOnlySpan<byte> input, byte[] output, byte[] options, ref IntPtr handle)
    {
        fixed (byte* source = input)
        fixed (byte* target = output)
        fixed (byte* policy = options)
        fixed (IntPtr* slot = &handle)
        {
            return writePath(source, (nuint)input.Length, target, (nuint)output.Length, policy, (nuint)options.Length, slot);
        }
    }

    /// <summary>Starts a session in memory, and writes its handle into <paramref name="handle"/>.</summary>
    /// <param name="data">The input workbook's bytes, which the engine copies; empty for none.</param>
    /// <param name="options">The options JSON, <c>{"policy": ...}</c>.</param>
    /// <param name="handle">The slot for the handle, meaningful only when the status is OK.</param>
    internal virtual int Bytes(ReadOnlySpan<byte> data, byte[] options, ref IntPtr handle)
    {
        fixed (byte* source = data)
        fixed (byte* policy = options)
        fixed (IntPtr* slot = &handle)
        {
            return writeBytes(source, (nuint)data.Length, policy, (nuint)options.Length, slot);
        }
    }

    /// <summary>Gives the session the next part of its lines.</summary>
    internal virtual int Send(IntPtr handle, ReadOnlySpan<byte> chunk)
    {
        fixed (byte* input = chunk)
        {
            return writeSend(handle, input, (nuint)chunk.Length);
        }
    }

    /// <summary>Calls <c>xlsx_graft_write_finish</c>, which ends the session's ops; the engine saves and verifies the workbook in that call.</summary>
    internal virtual int Finish(IntPtr handle) => writeFinish(handle);

    /// <summary>The status, and the result's JSON when the status is OK.</summary>
    internal virtual (int Status, byte[]? Json) Result(IntPtr handle) => Lent(writeResult, handle);

    /// <summary>
    /// The status, and the workbook of a session in memory that is ok;
    /// <see langword="null"/> for a status that is not OK and for a session
    /// with no workbook to give (one that writes a file).
    /// </summary>
    internal virtual (int Status, byte[]? Workbook) Workbook(IntPtr handle) => Lent(writeWorkbook, handle);

    /// <summary>
    /// Closes the handle: the result's JSON and the workbook bytes that
    /// <c>xlsx_graft_write_result</c> and <c>xlsx_graft_write_workbook</c>
    /// returned are freed.
    /// </summary>
    internal virtual int Close(IntPtr handle) => writeClose(handle);

    /// <summary>As <see cref="Capi.ErrorMessage"/>.</summary>
    internal virtual string ErrorMessage() => Capi.FailureText(errorMessage);

    /// <summary>As <see cref="Capi.ErrorDetail"/>.</summary>
    internal virtual string? ErrorDetail() => Capi.FailureDetail(errorDetail);

    private static (int Status, byte[]? Bytes) Lent(delegate* unmanaged[Cdecl]<IntPtr, byte**, nuint*, int> lend, IntPtr handle)
    {
        byte* address = null;
        nuint length = 0;
        var status = lend(handle, &address, &length);
        return (status, status == StatusDiagnostic.Ok ? Copy(address, length) : null);
    }

    private static byte[]? Copy(byte* address, nuint length) =>
        address == null ? null : new ReadOnlySpan<byte>(address, checked((int)length)).ToArray();
}
