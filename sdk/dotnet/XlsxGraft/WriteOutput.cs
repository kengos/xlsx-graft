// The value of the result of a write session.

using System.Diagnostics.CodeAnalysis;

namespace XlsxGraft;

/// <summary>What a write session of a <see cref="Writer"/> produced.</summary>
/// <param name="Workbook">The workbook's bytes, for a session in memory that is ok; else <see langword="null"/>.</param>
/// <param name="Sheets">The sheets of the workbook written. In this version, always empty.</param>
/// <param name="StylesPart">The cell formats of the workbook written, or <see langword="null"/>. In this version, always <see langword="null"/>.</param>
/// <param name="CarriedDiagnostics">The problems the input workbook already had. In this version, always empty.</param>
/// <param name="Stop">Which call of <c>build</c>'s op methods the engine stopped the session at, or <see langword="null"/>. In this version, always <see langword="null"/>.</param>
public sealed record WriteOutput(
    byte[]? Workbook,
    IReadOnlyList<WriteOutputSheet> Sheets,
    WriteOutputStylesPart? StylesPart,
    IReadOnlyList<Diagnostic> CarriedDiagnostics,
    WriteOutputStop? Stop)
{
    /// <summary>The workbook's bytes, for a session in memory that is ok; else <see langword="null"/>.</summary>
    [SuppressMessage(
        "Performance",
        "CA1819:Properties should not return arrays",
        Justification = "The bytes can be passed unchanged to File.WriteAllBytes or Results.File(byte[]); the engine's bytes are copied once either way.")]
    public byte[]? Workbook { get; init; } = Workbook;
}

/// <summary>One sheet of the workbook a session wrote.</summary>
/// <param name="Name">The sheet's name.</param>
/// <param name="Added">Whether the session added the sheet.</param>
/// <param name="FirstRow">The number of the first row the session wrote in the sheet, or <see langword="null"/>.</param>
/// <param name="LastRow">The number of the last row the session wrote in the sheet, or <see langword="null"/>.</param>
/// <param name="RowsOp">The op that wrote the sheet's rows, or <see langword="null"/>.</param>
public sealed record WriteOutputSheet(string Name, bool Added, int? FirstRow, int? LastRow, string? RowsOp);

/// <summary>The cell formats of a workbook a session wrote.</summary>
/// <param name="CellFormats">How many cell formats the workbook has.</param>
/// <param name="CellFormatsAdded">How many of them the session added.</param>
public sealed record WriteOutputStylesPart(int CellFormats, int CellFormatsAdded);

/// <summary>Where the engine stopped a session.</summary>
/// <param name="Call">The number of the call of <c>build</c>'s op methods, from 0.</param>
/// <param name="Item">The number of the element of the call's rows, from 0, or <see langword="null"/>.</param>
public sealed record WriteOutputStop(int Call, int? Item);
