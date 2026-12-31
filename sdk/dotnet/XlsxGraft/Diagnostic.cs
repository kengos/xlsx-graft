using System.Text.Json;

namespace XlsxGraft;

/// <summary>One thing the engine reported about a call.</summary>
/// <remarks>
/// The engine's own diagnostics (<see cref="Result.Diagnostics"/> of a read)
/// carry every field of the JSON every host prints. One the package makes
/// from a C ABI status is an <c>"error"</c> with <see cref="Args"/> and
/// <see cref="Location"/> empty objects and no <see cref="DecidedBy"/> or
/// <see cref="Fix"/>. Two diagnostics are equal when every field is, the JSON
/// ones compared by their content.
/// <para>
/// <see cref="Message"/> is one short line when it quotes a path, a sheet name
/// you gave or the operating system's words. When that cuts the text or takes a
/// character from it, <see cref="Detail"/> is the same message with the text
/// whole, so <c>Detail ?? Message</c> is all there is to show.
/// </para>
/// </remarks>
/// <param name="Code">The stable, machine-readable part.</param>
/// <param name="Severity"><c>"error"</c>, <c>"warn"</c> or <c>"notice"</c>.</param>
/// <param name="Message">The part for people.</param>
public sealed record Diagnostic(string Code, string Severity, string Message)
{
    // The args and location of a diagnostic the package makes: it has neither.
    private static readonly JsonElement None = JsonElement.Parse("{}");

    /// <summary>
    /// <see cref="Message"/> with the text it quotes whole, line feeds and
    /// control characters included, when <see cref="Message"/> cuts that text
    /// or takes a character from it; <see langword="null"/> when the message is
    /// whole, or when what it cuts is the workbook's or the engine's. It is the
    /// engine's <c>error.detail</c>, or made by the package for a diagnostic of
    /// its own, and always valid Unicode. A diagnostic the engine lists in
    /// <see cref="Result.Diagnostics"/> has none (<c>detail</c> in the
    /// <see cref="Args"/> of some codes is another thing: the workbook's words).
    /// </summary>
    public string? Detail { get; init; }

    /// <summary>The values the message was made from, a JSON object.</summary>
    public JsonElement Args { get; init; } = None;

    /// <summary>Where in the workbook, a JSON object (its <c>part</c>, cell, ...).</summary>
    public JsonElement Location { get; init; } = None;

    /// <summary>The rule that decided it (the JSON's <c>decidedBy</c>), when the engine names one.</summary>
    public JsonElement? DecidedBy { get; init; }

    /// <summary>How to fix it, when the engine says.</summary>
    public JsonElement? Fix { get; init; }

    /// <inheritdoc/>
    public bool Equals(Diagnostic? other) =>
        other is not null
        && Code == other.Code
        && Severity == other.Severity
        && Message == other.Message
        && Detail == other.Detail
        && JsonElement.DeepEquals(Args, other.Args)
        && JsonElement.DeepEquals(Location, other.Location)
        && SameJson(DecidedBy, other.DecidedBy)
        && SameJson(Fix, other.Fix);

    /// <summary>Hashed by code, severity, message and detail: the JSON fields have no hash of their content.</summary>
    /// <returns>The hash.</returns>
    public override int GetHashCode() => HashCode.Combine(Code, Severity, Message, Detail);

    private static bool SameJson(JsonElement? one, JsonElement? other) =>
        one is { } a && other is { } b ? JsonElement.DeepEquals(a, b) : one is null && other is null;
}
