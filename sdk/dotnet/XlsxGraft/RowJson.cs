// Writes a row as the engine is sent it: a WriteRow as an object with the keys
// row, height and cells, and the cells of a row as an array, each cell
// converted by CellJson.cs.

using System.Text.Json;

namespace XlsxGraft;

internal static class RowJson
{
    /// <summary>Writes <paramref name="row"/>; a number or height that is <see langword="null"/> is left out.</summary>
    /// <param name="writer">The writer.</param>
    /// <param name="row">The row.</param>
    /// <exception cref="ArgumentException">The height is NaN or an infinity, or a cell cannot be written.</exception>
    internal static void Write(Utf8JsonWriter writer, WriteRow row)
    {
        writer.WriteStartObject();
        if (row.Number is { } number)
        {
            writer.WriteNumber("row", number);
        }

        if (row.Height is { } height)
        {
            CellJson.Finite(height, "a row height");
            writer.WriteNumber("height", height);
        }

        writer.WritePropertyName("cells");
        Cells(writer, row.Cells);
        writer.WriteEndObject();
    }

    /// <summary>Writes <paramref name="cells"/> as an array, reading them once; <see langword="null"/> is written as <c>null</c>.</summary>
    /// <param name="writer">The writer.</param>
    /// <param name="cells">The value of each column from A.</param>
    /// <exception cref="ArgumentException">A cell cannot be written.</exception>
    internal static void Cells(Utf8JsonWriter writer, IEnumerable<object?>? cells)
    {
        if (cells is null)
        {
            writer.WriteNullValue();
            return;
        }

        writer.WriteStartArray();
        foreach (var cell in cells)
        {
            CellJson.Write(writer, cell);
        }

        writer.WriteEndArray();
    }
}
