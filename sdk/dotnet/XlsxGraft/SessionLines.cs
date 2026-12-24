// The lines of a write session that the arguments of a Writer method make:
// the create or open line that starts the session and the save line that ends
// it. Each is one line of JSON in UTF-8 with no line break.

using System.Buffers;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft;

internal static class SessionLines
{
    /// <summary>
    /// The <c>create</c> line. <c>default</c> is left out when it is
    /// <see langword="null"/>, and <c>rules</c> when no rule is given.
    /// </summary>
    /// <param name="default">The op's <c>default</c>, its keys written in camelCase.</param>
    /// <param name="targets">The rule <c>targets</c>.</param>
    /// <param name="bestEffort">The rule <c>bestEffort</c>.</param>
    /// <param name="allowFunctions">The rule <c>functions.allow</c>.</param>
    /// <param name="allowParts">The rule <c>parts.allow</c>.</param>
    /// <param name="failOn">The rule <c>failOn</c>.</param>
    /// <exception cref="ArgumentException"><paramref name="default"/> holds what JSON cannot write (NaN or an infinity, a string holding a lone surrogate, a <see cref="JsonValue"/> holding a value of a type that is not a JSON value, such as a <see cref="decimal"/>, the same key twice in a parsed object), or makes the <c>create</c> line nest more than 1000 deep.</exception>
    internal static byte[] Create(
        JsonObject? @default,
        IEnumerable<string>? targets,
        IEnumerable<string>? bestEffort,
        IEnumerable<string>? allowFunctions,
        IEnumerable<string>? allowParts,
        string? failOn) =>
        Line("create", writer =>
        {
            if (@default is not null)
            {
                writer.WritePropertyName("default");
                OpJson.Write(writer, @default, camel: true);
            }

            Rules(writer, targets, bestEffort, allowFunctions, allowParts, failOn);
        });

    /// <summary>The <c>open</c> line, its rules as for <see cref="Create"/>.</summary>
    /// <param name="targets">The rule <c>targets</c>.</param>
    /// <param name="bestEffort">The rule <c>bestEffort</c>.</param>
    /// <param name="allowFunctions">The rule <c>functions.allow</c>.</param>
    /// <param name="allowParts">The rule <c>parts.allow</c>.</param>
    /// <param name="failOn">The rule <c>failOn</c>.</param>
    internal static byte[] Open(
        IEnumerable<string>? targets,
        IEnumerable<string>? bestEffort,
        IEnumerable<string>? allowFunctions,
        IEnumerable<string>? allowParts,
        string? failOn) =>
        Line("open", writer => Rules(writer, targets, bestEffort, allowFunctions, allowParts, failOn));

    /// <summary>The <c>save</c> line, with no <c>properties</c> when neither date is given.</summary>
    /// <param name="created">The workbook's created date.</param>
    /// <param name="modified">The workbook's modified date.</param>
    /// <exception cref="ArgumentException">A date does not name a time zone; its parameter name is <c>created</c> or <c>modified</c>.</exception>
    internal static byte[] Save(WriteDate? created, WriteDate? modified)
    {
        var createdText = created?.Utc(nameof(created));
        var modifiedText = modified?.Utc(nameof(modified));
        return Line("save", writer =>
        {
            if (createdText is null && modifiedText is null)
            {
                return;
            }

            writer.WriteStartObject("properties");
            if (createdText is not null)
            {
                writer.WriteString("created", createdText);
            }

            if (modifiedText is not null)
            {
                writer.WriteString("modified", modifiedText);
            }

            writer.WriteEndObject();
        });
    }

    private static byte[] Line(string op, Action<Utf8JsonWriter> keys)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer, OpJson.Options))
        {
            writer.WriteStartObject();
            writer.WriteString("op", op);
            keys(writer);
            writer.WriteEndObject();
        }

        return buffer.WrittenSpan.ToArray();
    }

    private static void Rules(
        Utf8JsonWriter writer,
        IEnumerable<string>? targets,
        IEnumerable<string>? bestEffort,
        IEnumerable<string>? allowFunctions,
        IEnumerable<string>? allowParts,
        string? failOn)
    {
        if (targets is null && bestEffort is null && allowFunctions is null && allowParts is null && failOn is null)
        {
            return;
        }

        writer.WriteStartObject("rules");
        RulesJson.Write(writer, targets, bestEffort, allowFunctions, allowParts, failOn);
        writer.WriteEndObject();
    }
}
