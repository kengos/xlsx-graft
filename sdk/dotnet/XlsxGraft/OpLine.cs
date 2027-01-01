// The line of one op of an op method of WriteSession. Send takes the number of
// the call, writes the object {"op":...} with the keys and values the op method
// writes, and passes the line to the session's handle.

using System.Buffers;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft;

internal static class OpLine
{
    /// <summary>
    /// Takes the next call number, writes one line, an object with the key
    /// <c>op</c> and then the keys and values that
    /// <paramref name="members"/> writes, and passes the line to
    /// <paramref name="handle"/>. A call that throws while the members are
    /// written has taken its call number.
    /// </summary>
    /// <param name="handle">The session's handle.</param>
    /// <param name="op">The op's name.</param>
    /// <param name="members">Writes the op's keys and values after <c>op</c>.</param>
    /// <exception cref="ArgumentException">A value cannot be written.</exception>
    /// <exception cref="ObjectDisposedException">The session has ended.</exception>
    internal static void Send(WriteHandle handle, string op, Action<Utf8JsonWriter> members)
    {
        var number = handle.NextNumber();
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer, OpJson.Options))
        {
            writer.WriteStartObject();
            writer.WriteString("op", op);
            members(writer);
            writer.WriteEndObject();
        }

        handle.Line(buffer.WrittenSpan.ToArray(), number);
    }

    /// <summary>Writes a required key; a <see langword="null"/> value is written as <c>null</c>.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="key">The key.</param>
    /// <param name="value">The value.</param>
    /// <exception cref="ArgumentException">The value holds a lone surrogate.</exception>
    internal static void Required(Utf8JsonWriter writer, string key, string? value)
    {
        if (value is null)
        {
            writer.WriteNull(key);
        }
        else
        {
            writer.WriteString(key, OpJson.Unicode(value));
        }
    }

    /// <summary>Writes a required key, an array of strings; a <see langword="null"/> array or element is written as <c>null</c>.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="key">The key.</param>
    /// <param name="value">The strings, enumerated once.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    internal static void Required(Utf8JsonWriter writer, string key, IEnumerable<string>? value)
    {
        if (value is null)
        {
            writer.WriteNull(key);
            return;
        }

        writer.WriteStartArray(key);
        foreach (var item in value)
        {
            if (item is null)
            {
                writer.WriteNullValue();
            }
            else
            {
                writer.WriteStringValue(OpJson.Unicode(item));
            }
        }

        writer.WriteEndArray();
    }

    /// <summary>Writes a required key.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="key">The key.</param>
    /// <param name="value">The value.</param>
    internal static void Required(Utf8JsonWriter writer, string key, int value) => writer.WriteNumber(key, value);

    /// <summary>Writes a required key; a <see langword="null"/> value is written as <c>null</c>.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="key">The key.</param>
    /// <param name="value">The value.</param>
    /// <param name="subject">What the number is, at the start of the message of the exception.</param>
    /// <exception cref="ArgumentException">The value is NaN or an infinity.</exception>
    internal static void Required(Utf8JsonWriter writer, string key, double? value, string subject)
    {
        if (value is { } number)
        {
            CellJson.Finite(number, subject);
            writer.WriteNumber(key, number);
        }
        else
        {
            writer.WriteNull(key);
        }
    }

    /// <summary>Writes an optional key; nothing is written for <see langword="null"/>.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="key">The key.</param>
    /// <param name="value">The value.</param>
    /// <exception cref="ArgumentException">The value holds a lone surrogate.</exception>
    internal static void Optional(Utf8JsonWriter writer, string key, string? value)
    {
        if (value is not null)
        {
            writer.WriteString(key, OpJson.Unicode(value));
        }
    }

    /// <summary>Writes an optional key; nothing is written for <see langword="null"/>.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="key">The key.</param>
    /// <param name="value">The value.</param>
    internal static void Optional(Utf8JsonWriter writer, string key, int? value)
    {
        if (value is { } number)
        {
            writer.WriteNumber(key, number);
        }
    }

    /// <summary>Writes an optional key; nothing is written for <see langword="null"/>.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="key">The key.</param>
    /// <param name="value">The value.</param>
    internal static void Optional(Utf8JsonWriter writer, string key, bool? value)
    {
        if (value is { } flag)
        {
            writer.WriteBoolean(key, flag);
        }
    }

    /// <summary>Writes an optional key, the object's keys in camelCase; nothing is written for <see langword="null"/>.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="key">The key.</param>
    /// <param name="value">The value; it is not changed.</param>
    /// <exception cref="ArgumentException">The object holds what JSON cannot write.</exception>
    internal static void Optional(Utf8JsonWriter writer, string key, JsonObject? value)
    {
        if (value is not null)
        {
            writer.WritePropertyName(key);
            OpJson.Write(writer, value, camel: true);
        }
    }
}
