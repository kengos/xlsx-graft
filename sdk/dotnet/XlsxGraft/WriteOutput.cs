// The value of the result of a write session. Sheets, StylesPart and
// CarriedDiagnostics are the keys sheets, stylesPart and carriedDiagnostics of
// the engine's write result, read into .NET types. Workbook is the bytes the
// engine returned for a session in memory, and Stop is computed by the package.

using System.Diagnostics.CodeAnalysis;
using System.Globalization;
using System.Text;

namespace XlsxGraft;

/// <summary>
/// The value of the <see cref="Result{T}"/> of a write session of a
/// <see cref="Writer"/>. <see cref="Sheets"/>, <see cref="StylesPart"/> and
/// <see cref="CarriedDiagnostics"/> are the keys <c>sheets</c>,
/// <c>stylesPart</c> and <c>carriedDiagnostics</c> of the engine's write
/// result, read into .NET types; <see cref="Workbook"/> is the bytes the engine
/// returned for a session in memory; <see cref="Stop"/> is computed by the
/// package.
/// </summary>
/// <remarks>
/// <para>
/// A <see cref="WriteOutput"/> is the value of a failed result too. The value of the result is
/// <see langword="null"/> only when the package got no result JSON from the
/// engine that it could read: a status other than <c>XLSX_GRAFT_OK</c>, JSON
/// it cannot read, or a session whose handle could not be made (<c>build</c>
/// is then not called).
/// </para>
/// <para>
/// When the result is not ok, the engine returns no workbook, no sheets and no
/// styles part: <see cref="Workbook"/> is <see langword="null"/>,
/// <see cref="Sheets"/> is empty and <see cref="StylesPart"/> is
/// <see langword="null"/>.
/// </para>
/// <para>
/// Two outputs are equal when their <see cref="Workbook"/>s hold the same
/// bytes (or both are <see langword="null"/>), their <see cref="Sheets"/> and
/// <see cref="CarriedDiagnostics"/> hold equal elements in the same order, and
/// their <see cref="StylesPart"/>s and <see cref="Stop"/>s are equal.
/// <c>ToString</c> shows <see cref="Workbook"/> as its length in bytes only,
/// and the elements of the two lists.
/// </para>
/// </remarks>
/// <param name="Workbook">
/// The bytes of the workbook a session in memory wrote, when its result is ok;
/// <see langword="null"/> for a session that wrote a file and for a result that
/// is not ok.
/// </param>
/// <param name="Sheets">The sheets of the workbook written; empty when the result is not ok.</param>
/// <param name="StylesPart">
/// The cell formats of the workbook written; <see langword="null"/> when the
/// result is not ok, and when the styles part of the workbook written cannot be
/// read to count its cell formats.
/// </param>
/// <param name="CarriedDiagnostics">
/// The findings of the workbook written that the input workbook had too; empty
/// when the workbook written was not verified.
/// </param>
/// <param name="Stop">
/// Set only when the engine stopped the session at the send of an op a call of
/// <c>build</c> wrote. It is <see langword="null"/> when the session stopped at
/// the <c>create</c>, <c>open</c> or <c>save</c> line, at a fault the engine
/// finds when the session ends after the last chunk is sent (not at a send; the
/// <c>line</c> in the <see cref="Diagnostic.Location"/> of its diagnostic is
/// the line of the op, which may be in any chunk), when the engine stopped the
/// session for a fault whose diagnostic has no <c>line</c> (a part of the input
/// workbook that cannot be read, or an <c>io</c> error), and when it did not
/// stop.
/// </param>
public sealed record WriteOutput(
    byte[]? Workbook,
    IReadOnlyList<WriteOutputSheet> Sheets,
    WriteOutputStylesPart? StylesPart,
    IReadOnlyList<Diagnostic> CarriedDiagnostics,
    WriteOutputStop? Stop)
{
    /// <summary>
    /// The bytes of the workbook a session in memory wrote, when its result is
    /// ok; else <see langword="null"/>.
    /// </summary>
    [SuppressMessage(
        "Performance",
        "CA1819:Properties should not return arrays",
        Justification = "The bytes can be passed unchanged to File.WriteAllBytes or Results.File(byte[]); the engine's bytes are copied once either way.")]
    public byte[]? Workbook { get; init; } = Workbook;

    /// <inheritdoc/>
    public bool Equals(WriteOutput? other) =>
        other is not null
        && SameBytes(Workbook, other.Workbook)
        && Sheets.SequenceEqual(other.Sheets)
        && Equals(StylesPart, other.StylesPart)
        && CarriedDiagnostics.SequenceEqual(other.CarriedDiagnostics)
        && Equals(Stop, other.Stop);

    /// <summary>Hashed by the length of the workbook, how many elements each list has, the styles part and the stop.</summary>
    /// <returns>The hash.</returns>
    public override int GetHashCode() =>
        HashCode.Combine(Workbook?.Length, Sheets.Count, StylesPart, CarriedDiagnostics.Count, Stop);

    private static bool SameBytes(byte[]? one, byte[]? other) =>
        one is not null && other is not null ? one.AsSpan().SequenceEqual(other) : one is null && other is null;

    // What ToString shows between the braces. For a null member nothing follows "=", as in a record's ToString.
    private bool PrintMembers(StringBuilder builder)
    {
        var workbook = Workbook is null ? null : string.Create(CultureInfo.InvariantCulture, $"<{Workbook.Length} bytes>");
        builder.Append("Workbook = ").Append(workbook)
            .Append(", Sheets = [").AppendJoin(", ", Sheets)
            .Append("], StylesPart = ").Append(StylesPart)
            .Append(", CarriedDiagnostics = [").AppendJoin(", ", CarriedDiagnostics)
            .Append("], Stop = ").Append(Stop);
        return true;
    }
}
