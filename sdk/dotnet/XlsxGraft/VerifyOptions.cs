// Builds the options JSON of a verify call (engine/capi/include/xlsx_graft.h,
// § VERIFY): {"policy": <the checked policy or null>, "rules": {...}}, as
// UTF-8 bytes. RulesJson.cs writes the rules' keys. A string that is
// not Unicode (a lone surrogate) is written with U+FFFD in its place; the
// engine checks that string as it checks any other.

using System.Buffers;
using System.Text.Json;

namespace XlsxGraft;

internal static class VerifyOptions
{
    /// <summary>The most JSON the engine takes as the policy and the rules together.</summary>
    internal const int MaxBytes = 2 << 20;

    /// <summary>The options JSON as UTF-8 bytes.</summary>
    /// <param name="policy">The policy's JSON as the engine checked it, or <c>"null"</c>.</param>
    /// <param name="targets">The versions the workbook must run in.</param>
    /// <param name="bestEffort">The versions it should run in.</param>
    /// <param name="allowFunctions">Functions refused by default to let through.</param>
    /// <param name="allowParts">Kinds of part refused by default to let through.</param>
    /// <param name="failOn"><c>"warn"</c> to fail on a warning too.</param>
    /// <exception cref="ArgumentException">The options are more than 2 MiB of JSON.</exception>
    internal static byte[] Build(
        string policy,
        IEnumerable<string>? targets,
        IEnumerable<string>? bestEffort,
        IEnumerable<string>? allowFunctions,
        IEnumerable<string>? allowParts,
        string? failOn)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer))
        {
            writer.WriteStartObject();
            writer.WritePropertyName("policy");
            writer.WriteRawValue(policy, skipInputValidation: true);
            writer.WriteStartObject("rules");
            RulesJson.Write(writer, targets, bestEffort, allowFunctions, allowParts, failOn);
            writer.WriteEndObject();
            writer.WriteEndObject();
        }

        return buffer.WrittenCount <= MaxBytes
            ? buffer.WrittenSpan.ToArray()
            : throw new ArgumentException($"the policy and the rules are {buffer.WrittenCount} bytes of JSON; the engine takes {MaxBytes}");
    }
}
