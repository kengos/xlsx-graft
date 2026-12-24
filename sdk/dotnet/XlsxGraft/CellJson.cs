// Writes one cell of a row as the engine is sent it: null, a string, a bool, an
// integer from sbyte to ulong, a double or a float as a JSON value; a date, a
// time, a duration or a CellError as a tagged cell of one member
// ({"date":"2026-12-15"}); a JsonNode with its keys in camelCase (OpJson.cs).
// A value of another type is refused with ArgumentException. Whether a year, the hours of a duration or an integer
// above 2^53 is in range is checked by the engine, not by CellJson.

using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft;

internal static class CellJson
{
    /// <summary>Writes <paramref name="value"/> as the next value of <paramref name="writer"/>.</summary>
    /// <param name="writer">The writer.</param>
    /// <param name="value">The cell's value.</param>
    /// <exception cref="ArgumentException">The value is of a type a cell does not take, or holds what JSON cannot write.</exception>
    internal static void Write(Utf8JsonWriter writer, object? value)
    {
        switch (value)
        {
            case null:
                writer.WriteNullValue();
                break;
            case string text:
                writer.WriteStringValue(OpJson.Unicode(text));
                break;
            case bool flag:
                writer.WriteBooleanValue(flag);
                break;
            case sbyte or byte or short or ushort or int or uint or long:
                writer.WriteNumberValue(Convert.ToInt64(value, CultureInfo.InvariantCulture));
                break;
            case ulong number:
                writer.WriteNumberValue(number);
                break;
            case double number:
                Finite(number, "a cell value");
                writer.WriteNumberValue(number);
                break;
            case float number:
                // Written as a float: widened to a double, 0.1f would be written as 0.10000000149011612.
                Finite(number, "a cell value");
                writer.WriteNumberValue(number);
                break;
            case JsonNode node:
                OpJson.Write(writer, node, camel: true);
                break;
            default:
                if (!TryTag(value, out var tag, out var tagged))
                {
                    throw Refused(value);
                }

                writer.WriteStartObject();
                writer.WriteString(tag, OpJson.Unicode(tagged));
                writer.WriteEndObject();
                break;
        }
    }

    /// <summary>The tag and the text of the tagged cell a date, a time, a duration or a <see cref="CellError"/> is sent as.</summary>
    /// <param name="value">The cell's value.</param>
    /// <param name="tag">The tag, such as <c>date</c>; empty for a value of another type.</param>
    /// <param name="text">The text under the tag; empty for a value of another type.</param>
    /// <returns>Whether the value is sent as a tagged cell.</returns>
    internal static bool TryTag(object? value, out string tag, out string text)
    {
        (tag, text) = value switch
        {
            DateOnly date => ("date", date.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture)),
            DateTime time => ("datetime", WallClock(time)),
            DateTimeOffset time => ("datetime", WallClock(time.DateTime)),
            TimeOnly time => ("time", time.ToString("HH:mm:ss.fff", CultureInfo.InvariantCulture)),
            TimeSpan span => ("duration", DurationText(span)),
            CellError error => ("error", error.Text),
            _ => ("", ""),
        };
        return tag.Length > 0;
    }

    /// <summary>
    /// <paramref name="value"/> as <c>h:mm:ss.sss</c>, truncated toward zero to
    /// milliseconds, days counted as hours. A value still negative after the
    /// truncation starts with <c>-</c>.
    /// </summary>
    /// <param name="value">The duration.</param>
    internal static string DurationText(TimeSpan value)
    {
        // Integer division truncates toward zero, and the quotient of TimeSpan.MinValue can be negated.
        var millis = value.Ticks / TimeSpan.TicksPerMillisecond;
        var sign = millis < 0 ? "-" : "";
        var all = Math.Abs(millis);
        return string.Create(CultureInfo.InvariantCulture, $"{sign}{all / 3_600_000}:{all / 60_000 % 60:00}:{all / 1000 % 60:00}.{all % 1000:000}");
    }

    /// <summary>Refuses NaN and the infinities.</summary>
    /// <param name="value">The number.</param>
    /// <param name="subject">What the number is, at the start of the message.</param>
    /// <exception cref="ArgumentException">The number is NaN or an infinity.</exception>
    internal static void Finite(double value, string subject)
    {
        if (!double.IsFinite(value))
        {
            throw new ArgumentException($"{subject} is NaN or an infinity, which JSON cannot write");
        }
    }

    // From the year to the millisecond of the value's own fields; the Kind is not
    // used to convert the value.
    private static string WallClock(DateTime value) => value.ToString("yyyy-MM-dd'T'HH:mm:ss.fff", CultureInfo.InvariantCulture);

    private static ArgumentException Refused(object value)
    {
        var hint = value is decimal ? "; convert a decimal with (double)" : "";
        return new($"a cell value is null, a string, a bool, an integer from sbyte to ulong, a double, a float, a DateOnly, a DateTime, a DateTimeOffset, a TimeOnly, a TimeSpan, a CellError or a JsonNode, not {value.GetType()}{hint}");
    }
}
