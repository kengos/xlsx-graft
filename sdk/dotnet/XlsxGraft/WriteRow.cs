// The row of a sheet a write session writes with its number or height given:
// the public type a caller makes; RowJson.cs writes it as the engine is sent it.

namespace XlsxGraft;

/// <summary>A row to write, with its number and its height when they are given.</summary>
/// <remarks>Equality is the record's own: <paramref name="Cells"/> is compared by reference, not cell by cell.</remarks>
/// <param name="Cells">The value of each column from A; each is converted by the table of Cell values in docs/sdk.md.</param>
/// <param name="Number">The row's number, from 1; <see langword="null"/> to follow the row written before it.</param>
/// <param name="Height">The row's height in points; <see langword="null"/> to leave it unset.</param>
public sealed record WriteRow(IEnumerable<object?> Cells, int? Number = null, double? Height = null);
