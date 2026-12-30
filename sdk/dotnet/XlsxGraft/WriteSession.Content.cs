// The op methods of the ops of the engine's reference page write-ops-content
// that write one cell or set one property of a sheet. The op methods that write
// rows are in WriteSession.Rows.cs.

using System.Text.Json.Nodes;

namespace XlsxGraft;

public sealed partial class WriteSession
{
    // The keys that Cell writes itself, which its JsonObject value must not have.
    private static readonly string[] CellOpKeys = ["op", "sheet", "at"];

    /// <summary>Writes one cell (<c>cell</c>).</summary>
    /// <remarks>
    /// To write a style alone and keep the cell's value, call
    /// <see cref="StyleCell"/>.
    /// </remarks>
    /// <param name="sheet">The sheet.</param>
    /// <param name="at">The cell reference, such as <c>B3</c>.</param>
    /// <param name="value">
    /// The cell's value, converted by the table of Cell values in docs/sdk.md;
    /// <see langword="null"/> is sent as <c>"value":null</c>. A
    /// <see cref="JsonObject"/> is a tagged cell, its keys sent in camelCase.
    /// </param>
    /// <param name="style">The name of the cell's style; <see langword="null"/> sends no <c>style</c> key.</param>
    /// <param name="replaceFormat">
    /// Whether the format of the style replaces the cell's own format; when
    /// <see langword="false"/>, the style is laid over the cell's own format.
    /// <see langword="null"/> sends no <c>replaceFormat</c> key. The argument is
    /// written after the keys of a <see cref="JsonObject"/> value, so the engine
    /// uses the argument and not the <c>replaceFormat</c> key of the object.
    /// </param>
    /// <exception cref="ArgumentException">
    /// The value cannot be written, or it is a <see cref="JsonObject"/> with the
    /// key <c>op</c>, <c>sheet</c> or <c>at</c>, or with the key <c>style</c>
    /// while <paramref name="style"/> is given, or a string holds a lone
    /// surrogate.
    /// </exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void Cell(string sheet, string at, object? value, string? style = null, bool? replaceFormat = null) =>
        OpLine.Send(handle, "cell", writer =>
        {
            if (value is JsonObject cell && SetByCellOp(cell) is { } key)
            {
                throw new ArgumentException($"the cell JsonObject has the key {key}, which the cell op sets");
            }

            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "at", at);
            TaggedCell.WriteMembers(writer, value, style);
            OpLine.Optional(writer, "replaceFormat", replaceFormat);
        });

    // The first key of the cell op that the object has. A parsed object that has
    // a key twice makes the framework throw when it is first read, with that key
    // in its message, so the message is quoted.
    private static string? SetByCellOp(JsonObject cell)
    {
        try
        {
            return Array.Find(CellOpKeys, cell.ContainsKey);
        }
        catch (ArgumentException error)
        {
            throw new ArgumentException(Quoted.Of(error.Message), error);
        }
    }

    /// <summary>Writes the style of one cell and keeps the cell's value (a <c>cell</c> op with no value).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="at">The cell reference, such as <c>B3</c>.</param>
    /// <param name="style">The name of the cell's style.</param>
    /// <param name="replaceFormat">Whether the format of the style replaces the cell's own format; when <see langword="false"/>, the style is laid over the cell's own format. <see langword="null"/> sends no <c>replaceFormat</c> key.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void StyleCell(string sheet, string at, string style, bool? replaceFormat = null) =>
        OpLine.Send(handle, "cell", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "at", at);
            OpLine.Required(writer, "style", style);
            OpLine.Optional(writer, "replaceFormat", replaceFormat);
        });

    /// <summary>Merges a range of cells (<c>merge</c>).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="range">The range, such as <c>A1:B2</c>.</param>
    /// <param name="clearValues">Whether to clear the values of the range's cells other than its top-left cell; <see langword="null"/> sends no <c>clearValues</c> key.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void Merge(string sheet, string range, bool? clearValues = null) =>
        OpLine.Send(handle, "merge", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "range", range);
            OpLine.Optional(writer, "clearValues", clearValues);
        });

    /// <summary>Removes the merge of a range (<c>unmerge</c>).</summary>
    /// <param name="sheet">A sheet the workbook had.</param>
    /// <param name="range">The merged range.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void Unmerge(string sheet, string range) =>
        OpLine.Send(handle, "unmerge", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "range", range);
        });

    /// <summary>Gives columns a width, or removes the width they have (<c>columnWidth</c>).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="columns">A column or a range of columns, such as <c>B</c> or <c>B:D</c>.</param>
    /// <param name="width">The width in characters; <see langword="null"/> is sent as <c>null</c>, which removes the width.</param>
    /// <exception cref="ArgumentException">The width is NaN or an infinity, or a string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void ColumnWidth(string sheet, string columns, double? width) =>
        OpLine.Send(handle, "columnWidth", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "columns", columns);
            OpLine.Required(writer, "width", width, "a column width");
        });

    /// <summary>Gives a row a height, or removes the height it has (<c>rowHeight</c>).</summary>
    /// <param name="sheet">A sheet the workbook had.</param>
    /// <param name="row">The row's number, from 1.</param>
    /// <param name="height">The height in points; <see langword="null"/> is sent as <c>null</c>, which removes the height.</param>
    /// <exception cref="ArgumentException">The height is NaN or an infinity, or a string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void RowHeight(string sheet, int row, double? height) =>
        OpLine.Send(handle, "rowHeight", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "row", row);
            OpLine.Required(writer, "height", height, "a row height");
        });

    /// <summary>Freezes the first rows and columns of a sheet (<c>freezePanes</c>).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="rows">How many rows to freeze; <see langword="null"/> sends no <c>rows</c> key.</param>
    /// <param name="columns">How many columns to freeze; <see langword="null"/> sends no <c>columns</c> key.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void FreezePanes(string sheet, int? rows = null, int? columns = null) =>
        OpLine.Send(handle, "freezePanes", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Optional(writer, "rows", rows);
            OpLine.Optional(writer, "columns", columns);
        });

    /// <summary>Protects a sheet (<c>protectSheet</c>).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="password">The password; <see langword="null"/> sends no <c>password</c> key.</param>
    /// <param name="salt">The salt of the password's hash in base64; <see langword="null"/> sends no <c>salt</c> key.</param>
    /// <param name="spinCount">The spin count of the password's hash; <see langword="null"/> sends no <c>spinCount</c> key.</param>
    /// <param name="allow">What the protected sheet allows, its keys sent in camelCase; <see langword="null"/> sends no <c>allow</c> key.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate, or <paramref name="allow"/> holds what JSON cannot write.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void ProtectSheet(string sheet, string? password = null, string? salt = null, int? spinCount = null, JsonObject? allow = null) =>
        OpLine.Send(handle, "protectSheet", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Optional(writer, "password", password);
            OpLine.Optional(writer, "salt", salt);
            OpLine.Optional(writer, "spinCount", spinCount);
            OpLine.Optional(writer, "allow", allow);
        });

    /// <summary>Removes the protection of a sheet (<c>unprotectSheet</c>).</summary>
    /// <param name="sheet">A sheet the workbook had.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void UnprotectSheet(string sheet) =>
        OpLine.Send(handle, "unprotectSheet", writer => OpLine.Required(writer, "sheet", sheet));
}
