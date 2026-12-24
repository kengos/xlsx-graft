namespace XlsxGraft;

/// <summary>
/// The count of the cell formats (the <c>xf</c> elements of <c>cellXfs</c>) in
/// the styles part (<c>xl/styles.xml</c>) of the workbook a write session
/// wrote, as <see cref="WriteOutput.StylesPart"/>. The numbers are those of the
/// part, not of the <c>style</c> ops: a style no op used adds nothing, and two
/// styles that are the same cell format add one.
/// </summary>
/// <param name="CellFormats">How many cell formats the part has (0 for a workbook with no styles part).</param>
/// <param name="CellFormatsAdded">
/// <paramref name="CellFormats"/> less the number the workbook had before the
/// session (for a created workbook, the built-in blank one).
/// </param>
public sealed record WriteOutputStylesPart(int CellFormats, int CellFormatsAdded);
