// Splits the rows of a rows, appendRows or replaceRows op into the lines of one
// or more ops of the same name on the same sheet, so that the rows are read one
// at a time and no line grows with the number of rows.
//
// A line is closed before the row that would make it longer than the limit; a
// row that alone makes a line longer than the limit is a line of its own, and
// the engine decides whether it is too large. The engine numbers a row that
// leaves out "row" after the row before it, also when that row is in the op
// line before, so splitting the rows changes no row number.

using System.Buffers;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft;

internal static class RowsOpLines
{
    /// <summary>
    /// Each line of the ops <paramref name="op"/> on <paramref name="sheet"/>,
    /// without a line break, with which element of <paramref name="rows"/> its
    /// first row is (from 0; 0 for a line that holds no row). The keys of a line
    /// are <c>op</c>, <c>sheet</c>, <c>columns</c> (when given) and <c>rows</c>,
    /// in that order.
    /// </summary>
    /// <remarks>
    /// Nothing is read before the caller reads the first line. When a line that
    /// is not the last is returned, one row past the line has been read, and no
    /// more. The enumerator of <paramref name="rows"/> is disposed of when the
    /// lines end, when reading a row throws, and when the caller stops reading
    /// the lines (by disposing of the enumerator of the lines). Empty rows give
    /// one line with no rows; <see langword="null"/> rows give one line with
    /// <c>"rows":null</c>.
    /// </remarks>
    /// <param name="op">The op's name.</param>
    /// <param name="sheet">The sheet.</param>
    /// <param name="rows">The rows, each as <see cref="RowJson.Item"/> takes it.</param>
    /// <param name="columns">The declaration of each column from A; <see langword="null"/> writes no <c>columns</c> key.</param>
    /// <param name="limit">The most bytes a line may have, except a line of a single row that is longer.</param>
    /// <exception cref="ArgumentException">
    /// An element is not a row, or a value cannot be written; only the lines
    /// completed before the failing row have been returned.
    /// </exception>
    internal static IEnumerable<(byte[] Json, int FirstItem)> Lines(
        string op, string sheet, IEnumerable<object?>? rows, IEnumerable<JsonObject>? columns, int limit)
    {
        // The object up to the value of "rows", without its closing brace.
        var head = Head(op, sheet, columns);
        if (rows is null)
        {
            yield return ([.. head, .. "null}"u8], 0);
            yield break;
        }

        var line = Started(head);

        // The bytes of a line that holds no row.
        var empty = line.WrittenCount;
        var row = new ArrayBufferWriter<byte>();
        using var writer = new Utf8JsonWriter(row, OpJson.Options);
        var first = 0;
        var index = 0;
        foreach (var item in rows)
        {
            row.ResetWrittenCount();
            writer.Reset(row);
            RowJson.Item(writer, item);
            writer.Flush();

            // 3 more bytes: the "," before the row and the "]}" that ends the line.
            if (line.WrittenCount > empty && line.WrittenCount + row.WrittenCount + 3 > limit)
            {
                yield return (Ended(line), first);

                // A new buffer for the line, so that the buffer of a long line
                // is not kept. The buffer of the row is reused, so it stays as
                // large as the longest row written so far.
                line = Started(head);
                first = index;
            }

            if (line.WrittenCount > empty)
            {
                line.Write(","u8);
            }

            line.Write(row.WrittenSpan);
            index++;
        }

        yield return (Ended(line), first);
    }

    private static byte[] Head(string op, string sheet, IEnumerable<JsonObject>? columns)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer, OpJson.Options))
        {
            writer.WriteStartObject();
            writer.WriteString("op", op);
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
        }

        return buffer.WrittenSpan.ToArray();
    }

    private static ArrayBufferWriter<byte> Started(byte[] head)
    {
        var line = new ArrayBufferWriter<byte>();
        line.Write(head);
        line.Write("["u8);
        return line;
    }

    private static byte[] Ended(ArrayBufferWriter<byte> line)
    {
        line.Write("]}"u8);
        return line.WrittenSpan.ToArray();
    }
}
