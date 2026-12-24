// Writes a row as the engine is sent it: a WriteRow as an object with the keys
// row, height and cells, and the cells of a row as an array, each cell
// converted by CellJson.cs. An element of the rows of a row method is a
// WriteRow, a JsonObject or a sequence of cells.

using System.Collections;
using System.Text.Json;
using System.Text.Json.Nodes;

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

    /// <summary>
    /// Writes <paramref name="row"/>, one element of the rows of a row method:
    /// a <see cref="WriteRow"/>, a <see cref="JsonObject"/> (written as JSON,
    /// the keys at every depth in camelCase) or a sequence of cells.
    /// </summary>
    /// <param name="writer">The writer.</param>
    /// <param name="row">The element.</param>
    /// <exception cref="ArgumentException">The element is not a row, or a value of it cannot be written.</exception>
    internal static void Item(Utf8JsonWriter writer, object? row)
    {
        switch (row)
        {
            case WriteRow written:
                Write(writer, written);
                break;
            case JsonObject map:
                OpJson.Write(writer, map, camel: true);
                break;
            case not null when IsDictionary(row):
                throw new ArgumentException("a row is a dictionary; give a row with a number or a height as a WriteRow, or as a JsonObject");
            case string:
                throw NotARow(row);
            case IEnumerable cells:
                writer.WriteStartObject();
                writer.WritePropertyName("cells");
                Cells(writer, cells.Cast<object?>());
                writer.WriteEndObject();
                break;
            default:
                throw NotARow(row);
        }
    }

    // A dictionary implements IEnumerable, but its elements are pairs of a key
    // and a value, not cells, so Item refuses it.
    private static bool IsDictionary(object row) =>
        row is IDictionary
        || row.GetType().GetInterfaces().Any(type =>
            type.IsGenericType
            && (type.GetGenericTypeDefinition() == typeof(IDictionary<,>) || type.GetGenericTypeDefinition() == typeof(IReadOnlyDictionary<,>)));

    private static ArgumentException NotARow(object? row)
    {
        var given = row is null ? "null" : $"a {row.GetType()}";
        return new($"a row is {given}; a row is a sequence of cells, a JsonObject or a WriteRow");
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
