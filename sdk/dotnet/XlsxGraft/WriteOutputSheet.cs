namespace XlsxGraft;

/// <summary>
/// One sheet of the workbook a write session wrote, in the order of the
/// workbook, hidden sheets included. It is an entry of
/// <see cref="WriteOutput.Sheets"/>, made from one object of the engine's
/// <c>sheets</c>.
/// </summary>
/// <remarks>
/// <para>
/// <see cref="FirstRow"/> and <see cref="LastRow"/> are the first and last row
/// with a cell or a height that the session wrote to the sheet, not the extent
/// of the sheet. For a sheet the session added they are the rows of the
/// <c>rows</c> and <c>cell</c> ops; for a sheet the workbook had, the rows of
/// <c>appendRows</c> and <c>replaceRows</c> ops. After <c>appendRows</c> the
/// rows above <see cref="FirstRow"/> are still in the sheet, and after
/// <c>appendRows</c> or <c>replaceRows</c>, <see cref="LastRow"/> is also the
/// last row of the sheet. Both are <see langword="null"/> when the session
/// wrote no row to the sheet.
/// </para>
/// <para>
/// <see cref="RowsOp"/> is <c>"appendRows"</c> or <c>"replaceRows"</c> when one
/// of those ops named a sheet the workbook had (also when it wrote no row), and
/// <see langword="null"/> for every other sheet. <see langword="null"/> does
/// not mean the sheet is unchanged.
/// </para>
/// </remarks>
/// <param name="Name">The sheet's name.</param>
/// <param name="Added">Whether the session added the sheet.</param>
/// <param name="FirstRow">The number of the first row the session wrote to the sheet, or <see langword="null"/>.</param>
/// <param name="LastRow">The number of the last row the session wrote to the sheet, or <see langword="null"/>.</param>
/// <param name="RowsOp"><c>"appendRows"</c>, <c>"replaceRows"</c> or <see langword="null"/>.</param>
public sealed record WriteOutputSheet(string Name, bool Added, int? FirstRow, int? LastRow, string? RowsOp);
