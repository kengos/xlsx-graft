// Writes the value and the style of a cell into the object of a cell op: the
// members of a tagged cell given as a JsonObject, the tag of a date, a time, a
// duration or a CellError, or the key "value" for any other cell value.

using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft;

internal static class TaggedCell
{
    /// <summary>Writes the members for <paramref name="value"/> and <paramref name="style"/> into the object <paramref name="writer"/> has started.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="value">The cell's value; <see langword="null"/> is written as <c>"value":null</c>.</param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> writes no <c>style</c> key.</param>
    /// <exception cref="ArgumentException">
    /// The value cannot be written (as for <see cref="CellJson.Write"/>), or it
    /// is a <see cref="JsonObject"/> with the key <c>style</c> and a style is given.
    /// </exception>
    internal static void WriteMembers(Utf8JsonWriter writer, object? value, string? style)
    {
        if (value is JsonObject cell)
        {
            if (style is not null && cell.ContainsKey("style"))
            {
                throw new ArgumentException("a cell JsonObject has the key style and the style argument is given too; give only one of them");
            }

            OpJson.Members(writer, cell, camel: true);
        }
        else if (CellJson.TryTag(value, out var tag, out var text))
        {
            writer.WriteString(tag, OpJson.Unicode(text));
        }
        else
        {
            writer.WritePropertyName("value");
            CellJson.Write(writer, value);
        }

        if (style is not null)
        {
            writer.WriteString("style", OpJson.Unicode(style));
        }
    }
}
