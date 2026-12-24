// The op methods that write rows: rows, appendRows and replaceRows. Each reads
// the rows one at a time and sends them as the lines of one or more ops of the
// same name on the same sheet (RowsOpLines.cs).

using System.Text.Json.Nodes;

namespace XlsxGraft;

public sealed partial class WriteSession
{
    /// <summary>Writes rows to a sheet the session added (<c>rows</c>).</summary>
    /// <remarks>
    /// Each element of <paramref name="rows"/> is a sequence of cells (such as an
    /// array or a <see cref="JsonArray"/>, but not a <see cref="string"/> or a
    /// dictionary), a <see cref="JsonObject"/> with the keys
    /// <c>row</c>, <c>height</c> and <c>cells</c> (its keys sent in camelCase),
    /// or a <see cref="WriteRow"/>. Each cell of a sequence or of a
    /// <see cref="WriteRow"/> is converted by the table of Cell values in
    /// docs/sdk.md; the cells of a <see cref="JsonObject"/> are sent as JSON.
    /// <para>
    /// The rows are read one at a time and sent as the lines of one or more ops,
    /// so the memory used does not grow with the number of rows; a row that
    /// leaves out its number is numbered after the row before it, also across
    /// two ops. The method first sends the ops written so far, and does not call
    /// <c>GetEnumerator</c> on <paramref name="rows"/> when the session has
    /// stopped. When the engine stops the session at an op line of the rows, no
    /// more rows are read. The method disposes of the enumerator it got, also
    /// when it stops reading and when an exception is thrown. When an exception
    /// is thrown while a row is read or written, the op lines completed before
    /// that row have been sent. The rows read after the last completed op line
    /// are not sent, also when <c>build</c> catches the exception and goes on.
    /// </para>
    /// </remarks>
    /// <param name="sheet">The sheet.</param>
    /// <param name="rows">The rows, read at most once; <see langword="null"/> is sent as <c>null</c>.</param>
    /// <param name="columns">The declaration of each column from A, its keys sent in camelCase; <see langword="null"/> sends no <c>columns</c> key.</param>
    /// <exception cref="ArgumentException">An element is not a row, or a value cannot be written.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void Rows(string sheet, IEnumerable<object?> rows, IEnumerable<JsonObject>? columns = null) =>
        RowsOp("rows", sheet, rows, columns);

    /// <summary>Writes rows after the last row of a sheet the workbook had (<c>appendRows</c>).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="rows">As for <see cref="Rows"/>.</param>
    /// <param name="columns">As for <see cref="Rows"/>.</param>
    /// <exception cref="ArgumentException">As for <see cref="Rows"/>.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void AppendRows(string sheet, IEnumerable<object?> rows, IEnumerable<JsonObject>? columns = null) =>
        RowsOp("appendRows", sheet, rows, columns);

    /// <summary>Writes rows in place of the rows of a sheet the workbook had (<c>replaceRows</c>).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="rows">As for <see cref="Rows"/>.</param>
    /// <param name="columns">As for <see cref="Rows"/>.</param>
    /// <exception cref="ArgumentException">As for <see cref="Rows"/>.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void ReplaceRows(string sheet, IEnumerable<object?> rows, IEnumerable<JsonObject>? columns = null) =>
        RowsOp("replaceRows", sheet, rows, columns);

    private void RowsOp(string op, string sheet, IEnumerable<object?>? rows, IEnumerable<JsonObject>? columns)
    {
        var number = handle.NextNumber();
        if (handle.Stopped())
        {
            return;
        }

        foreach (var (json, firstItem) in RowsOpLines.Lines(op, sheet, rows, columns, handle.LineBytes))
        {
            handle.Line(json, number, firstItem);
            if (handle.Stopped())
            {
                return;
            }
        }
    }
}
