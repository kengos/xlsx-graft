// Writes a JSON value of an op as the engine is sent it: compact, on one line,
// in UTF-8. A character outside ASCII is written as UTF-8 (one outside the
// Basic Multilingual Plane as a \uXXXX surrogate pair), because the engine's
// limit on a line counts UTF-8 bytes. The value is only read: no node is
// changed or given another parent.
//
// Utf8JsonWriter writes U+FFFD for a lone surrogate without an error, so each
// key and string is checked by OpJson.Unicode, which throws ArgumentException
// for a lone surrogate.
//
// A JsonValue can hold any .NET object, so what each holds is checked: parsed
// JSON, a string, a bool, an integer from sbyte to ulong, a double or a float.
// A JsonValue holding a value of another type, such as a decimal, a Guid or a
// DateTime, is refused. A DateTime is refused although CellJson writes a
// DateTime given as the cell value itself as a tagged cell.

using System.Buffers;
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft;

internal static class OpJson
{
    /// <summary>The options of the writer of a line of ops.</summary>
    internal static readonly JsonWriterOptions Options = new() { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    /// <summary><paramref name="value"/> as one line of JSON.</summary>
    /// <param name="value">The value; <see langword="null"/> is written as <c>null</c>.</param>
    /// <param name="camel">Whether to write each key of each object in camelCase (<c>row_height</c> as <c>rowHeight</c>).</param>
    /// <exception cref="ArgumentException">The value holds what JSON cannot write (NaN or an infinity, a string holding a lone surrogate, a <see cref="JsonValue"/> holding a value of a type that is not a JSON value, such as a <see cref="decimal"/>, the same key twice in a parsed object), or nests more than 1000 deep.</exception>
    internal static byte[] Line(JsonNode? value, bool camel)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer, Options))
        {
            Write(writer, value, camel);
        }

        return buffer.WrittenSpan.ToArray();
    }

    /// <summary>Writes <paramref name="value"/> as the next value of <paramref name="writer"/>.</summary>
    /// <param name="writer">The writer.</param>
    /// <param name="value">As for <see cref="Line"/>.</param>
    /// <param name="camel">As for <see cref="Line"/>.</param>
    /// <exception cref="ArgumentException">As for <see cref="Line"/>.</exception>
    internal static void Write(Utf8JsonWriter writer, JsonNode? value, bool camel)
    {
        try
        {
            Node(writer, value, camel);
        }
        catch (Exception error) when (Unwritable(error))
        {
            throw Refused(error);
        }
    }

    /// <summary>Writes the members of <paramref name="members"/> into the object <paramref name="writer"/> has started.</summary>
    /// <param name="writer">The writer, inside an object.</param>
    /// <param name="members">The object whose members are written.</param>
    /// <param name="camel">As for <see cref="Line"/>.</param>
    /// <exception cref="ArgumentException">As for <see cref="Line"/>.</exception>
    internal static void Members(Utf8JsonWriter writer, JsonObject members, bool camel)
    {
        try
        {
            EachMember(writer, members, camel);
        }
        catch (Exception error) when (Unwritable(error))
        {
            throw Refused(error);
        }
    }

    /// <summary>The first of <paramref name="keys"/> that <paramref name="members"/> has, or <see langword="null"/>.</summary>
    /// <param name="members">The object; the framework reads a parsed one when it is first asked for a key.</param>
    /// <param name="keys">The keys to look for.</param>
    /// <exception cref="ArgumentException">The framework cannot read the object (the same key twice, a key holding a lone surrogate).</exception>
    internal static string? FirstKey(JsonObject members, string[] keys)
    {
        try
        {
            return Array.Find(keys, members.ContainsKey);
        }
        catch (Exception error) when (Unwritable(error))
        {
            throw Refused(error);
        }
    }

    /// <summary><paramref name="text"/>, checked to be a string UTF-8 can encode.</summary>
    /// <param name="text">The string.</param>
    /// <exception cref="ArgumentException">The string holds a lone surrogate.</exception>
    internal static string Unicode(string text) =>
        Capi.Utf8(text) is null ? throw new ArgumentException("a string holds a lone surrogate, which UTF-8 cannot encode") : text;

    private static bool Unwritable(Exception error) =>
        error is ArgumentException or InvalidOperationException or NotSupportedException or JsonException;

    // The message of an exception of the framework is quoted: it can hold a key
    // of the caller's. A Refusal can be longer than a quote and is given whole.
    private static ArgumentException Refused(Exception error)
    {
        var why = error is Refusal ? error.Message : Quoted.Of(error.Message);
        return new($"the value cannot be written as JSON: {why}", error);
    }

    // Utf8JsonWriter throws InvalidOperationException for nesting deeper than
    // 1000, so Node calls itself at most 1000 deep.
    private static void Node(Utf8JsonWriter writer, JsonNode? node, bool camel)
    {
        switch (node)
        {
            case null:
                writer.WriteNullValue();
                break;
            case JsonObject members:
                writer.WriteStartObject();
                EachMember(writer, members, camel);
                writer.WriteEndObject();
                break;
            case JsonArray items:
                writer.WriteStartArray();
                foreach (var item in items)
                {
                    Node(writer, item, camel);
                }

                writer.WriteEndArray();
                break;
            default:
                Held(node.AsValue());
                node.WriteTo(writer);
                break;
        }
    }

    // TryGetValue<JsonElement> is true for a JsonValue holding a JsonElement
    // (parsed JSON, or JsonValue.Create(JsonElement)). For any other JsonValue,
    // GetValue<object> returns the object the JsonValue was made from.
    private static void Held(JsonValue value)
    {
        if (value.TryGetValue<string>(out var text))
        {
            _ = Unicode(text);
        }
        else if (!value.TryGetValue<JsonElement>(out _))
        {
            var held = value.GetValue<object>();
            if (held is not (bool or sbyte or byte or short or ushort or int or uint or long or ulong or double or float))
            {
                var hint = held is decimal ? "; convert a decimal with (double)" : "";
                throw new Refusal($"a JsonValue holds a {held.GetType()}; a JsonValue holds only a string, a bool, an integer from sbyte to ulong, a double, a float or parsed JSON{hint}");
            }
        }
    }

    private static void EachMember(Utf8JsonWriter writer, JsonObject members, bool camel)
    {
        foreach (var (key, member) in members)
        {
            writer.WritePropertyName(Unicode(camel ? CamelCase(key) : key));
            Node(writer, member, camel);
        }
    }

    // Each `_` before a lowercase ASCII letter or an ASCII digit is left out,
    // and that character is written in uppercase.
    private static string CamelCase(string key)
    {
        var camel = new StringBuilder(key.Length);
        var upper = false;
        for (var index = 0; index < key.Length; index++)
        {
            var next = index + 1 < key.Length ? key[index + 1] : '\0';
            if (key[index] == '_' && (char.IsAsciiLetterLower(next) || char.IsAsciiDigit(next)))
            {
                upper = true;
                continue;
            }

            camel.Append(upper ? char.ToUpperInvariant(key[index]) : key[index]);
            upper = false;
        }

        return camel.ToString();
    }

    // A refusal whose words are this package's, which Refused does not quote.
    private sealed class Refusal(string message) : ArgumentException(message);
}
