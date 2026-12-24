// The op methods that write rows: rows, appendRows and replaceRows. Each sends
// all the rows it is given as the line of one op.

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
    /// </remarks>
    /// <param name="sheet">The sheet.</param>
    /// <param name="rows">The rows, read once; <see langword="null"/> is sent as <c>null</c>.</param>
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

    private void RowsOp(string op, string sheet, IEnumerable<object?>? rows, IEnumerable<JsonObject>? columns) =>
        OpLine.Send(handle, op, writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            if (columns is not null)
            {
                writer.WritePropertyName("columns");
                writer.WriteStartArray();
                foreach (var column in columns)
                {
                    OpJson.Write(writer, column, camel: true);
                }

                writer.WriteEndArray();
            }

            writer.WritePropertyName("rows");
            if (rows is null)
            {
                writer.WriteNullValue();
                return;
            }

            writer.WriteStartArray();
            foreach (var row in rows)
            {
                RowJson.Item(writer, row);
            }

            writer.WriteEndArray();
        });
}
