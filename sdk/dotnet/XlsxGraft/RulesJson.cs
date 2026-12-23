// Writes the keys of the caller's rules as the engine names them (targets,
// bestEffort, functions.allow, parts.allow, failOn). A rule the caller did
// not give (null) is not written. RulesJson does not check a value: a value the
// engine does not take is a diagnostic of the engine's (rules_invalid,
// target_invalid).

using System.Text.Json;

namespace XlsxGraft;

internal static class RulesJson
{
    /// <summary>Writes the rules' keys into the object <paramref name="writer"/> has open.</summary>
    /// <param name="writer">The writer, whose current object is the rules.</param>
    /// <param name="targets">The versions the workbook must run in.</param>
    /// <param name="bestEffort">The versions the workbook should run in.</param>
    /// <param name="allowFunctions">Functions refused by default to let through.</param>
    /// <param name="allowParts">Kinds of part refused by default to let through.</param>
    /// <param name="failOn"><c>"warn"</c> to fail on a warning too.</param>
    internal static void Write(
        Utf8JsonWriter writer,
        IEnumerable<string>? targets,
        IEnumerable<string>? bestEffort,
        IEnumerable<string>? allowFunctions,
        IEnumerable<string>? allowParts,
        string? failOn)
    {
        Strings(writer, "targets", targets);
        Strings(writer, "bestEffort", bestEffort);
        Allow(writer, "functions", allowFunctions);
        Allow(writer, "parts", allowParts);
        if (failOn is not null)
        {
            writer.WriteString("failOn", failOn);
        }
    }

    private static void Allow(Utf8JsonWriter writer, string name, IEnumerable<string>? allow)
    {
        if (allow is null)
        {
            return;
        }

        writer.WriteStartObject(name);
        Strings(writer, "allow", allow);
        writer.WriteEndObject();
    }

    private static void Strings(Utf8JsonWriter writer, string name, IEnumerable<string>? values)
    {
        if (values is null)
        {
            return;
        }

        writer.WriteStartArray(name);
        foreach (var value in values)
        {
            writer.WriteStringValue(value);
        }

        writer.WriteEndArray();
    }
}
