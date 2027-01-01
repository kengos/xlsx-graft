// The op methods of the ops of the engine's reference page write-ops-tables:
// a table, and the filter of a sheet.

namespace XlsxGraft;

public sealed partial class WriteSession
{
    /// <summary>Adds a table, whose header row the op writes (<c>addTable</c>).</summary>
    /// <remarks>
    /// On a sheet the session added, call this before the rows of the table:
    /// the rows written after it are below its header.
    /// </remarks>
    /// <param name="sheet">The sheet.</param>
    /// <param name="name">The table's name, which formulas use.</param>
    /// <param name="at">The top-left cell of the table, in its header row, such as <c>A1</c>.</param>
    /// <param name="columns">The names of the columns, from the left; <see langword="null"/> is sent as <c>null</c>.</param>
    /// <param name="lastRow">The table's last row, at least the row below the header row; <see langword="null"/> sends no <c>lastRow</c> key, and the table ends at the last row the sheet has when the workbook is saved, whatever its columns, and at least at the row below the header row.</param>
    /// <param name="tableStyle">A table style built into Excel, or <c>none</c> for no style; <see langword="null"/> sends no <c>tableStyle</c> key, and the style is <c>TableStyleMedium2</c>.</param>
    /// <param name="filterButtons">Whether the header cells have filter buttons; <see langword="null"/> sends no <c>filterButtons</c> key, and they do.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void AddTable(
        string sheet,
        string name,
        string at,
        IEnumerable<string> columns,
        int? lastRow = null,
        string? tableStyle = null,
        bool? filterButtons = null) =>
        OpLine.Send(handle, "addTable", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "name", name);
            OpLine.Required(writer, "at", at);
            OpLine.Required(writer, "columns", columns);
            OpLine.Optional(writer, "lastRow", lastRow);
            OpLine.Optional(writer, "tableStyle", tableStyle);
            OpLine.Optional(writer, "filterButtons", filterButtons);
        });

    /// <summary>Gives the sheet the filter buttons of a range, or removes the filter (<c>autoFilter</c>).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="range">The range, from the row of the headers to the last row, such as <c>A1:D10</c>; <see langword="null"/> is sent as <c>null</c>, which removes the filter.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void AutoFilter(string sheet, string? range) =>
        OpLine.Send(handle, "autoFilter", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "range", range);
        });
}
