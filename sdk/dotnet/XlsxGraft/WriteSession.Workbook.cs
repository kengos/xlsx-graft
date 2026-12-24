// The op methods of the ops of the engine's reference page write-ops-workbook:
// the sheets, the defined names and the styles of a session.

using System.Text.Json.Nodes;

namespace XlsxGraft;

public sealed partial class WriteSession
{
    /// <summary>Adds a sheet (<c>addSheet</c>).</summary>
    /// <param name="name">The sheet's name.</param>
    /// <param name="position">Where the sheet goes, counted from 1; <see langword="null"/> puts it last.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void AddSheet(string name, int? position = null) =>
        OpLine.Send(handle, "addSheet", writer =>
        {
            OpLine.Required(writer, "name", name);
            OpLine.Optional(writer, "position", position);
        });

    /// <summary>Gives a sheet a new name (<c>renameSheet</c>).</summary>
    /// <param name="sheet">The sheet to rename.</param>
    /// <param name="name">The sheet's new name.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void RenameSheet(string sheet, string name) =>
        OpLine.Send(handle, "renameSheet", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "name", name);
        });

    /// <summary>Deletes a sheet (<c>deleteSheet</c>).</summary>
    /// <param name="sheet">The sheet to delete.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void DeleteSheet(string sheet) =>
        OpLine.Send(handle, "deleteSheet", writer => OpLine.Required(writer, "sheet", sheet));

    /// <summary>Moves a sheet (<c>moveSheet</c>).</summary>
    /// <param name="sheet">The sheet to move.</param>
    /// <param name="position">The sheet's new position, counted from 1.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void MoveSheet(string sheet, int position) =>
        OpLine.Send(handle, "moveSheet", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "position", position);
        });

    /// <summary>Makes a sheet visible, hidden or very hidden (<c>setSheetState</c>).</summary>
    /// <param name="sheet">The sheet whose state is set.</param>
    /// <param name="state"><c>visible</c>, <c>hidden</c> or <c>veryHidden</c>.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void SetSheetState(string sheet, string state) =>
        OpLine.Send(handle, "setSheetState", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "state", state);
        });

    /// <summary>Makes a sheet the active sheet (<c>activateSheet</c>).</summary>
    /// <param name="sheet">The sheet to activate.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void ActivateSheet(string sheet) =>
        OpLine.Send(handle, "activateSheet", writer => OpLine.Required(writer, "sheet", sheet));

    /// <summary>Sets a defined name to a formula (<c>setDefinedName</c>).</summary>
    /// <param name="name">The defined name.</param>
    /// <param name="formula">The formula, without a leading <c>=</c>.</param>
    /// <param name="scope">The sheet the name is scoped to; <see langword="null"/> scopes it to the workbook.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void SetDefinedName(string name, string formula, string? scope = null) =>
        OpLine.Send(handle, "setDefinedName", writer =>
        {
            OpLine.Required(writer, "name", name);
            OpLine.Required(writer, "formula", formula);
            OpLine.Optional(writer, "scope", scope);
        });

    /// <summary>Removes a defined name (<c>removeDefinedName</c>).</summary>
    /// <param name="name">The defined name.</param>
    /// <param name="scope">The sheet the name is scoped to; <see langword="null"/> means the workbook.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void RemoveDefinedName(string name, string? scope = null) =>
        OpLine.Send(handle, "removeDefinedName", writer =>
        {
            OpLine.Required(writer, "name", name);
            OpLine.Optional(writer, "scope", scope);
        });

    /// <summary>
    /// Declares a style under a name (<c>style</c>). The keys of each
    /// <see cref="JsonObject"/>, at any depth, are sent in camelCase; the
    /// objects are not changed.
    /// </summary>
    /// <param name="name">The style's name.</param>
    /// <param name="font">The font; <see langword="null"/> sends no <c>font</c> key.</param>
    /// <param name="fill">The pattern fill; <see langword="null"/> sends no <c>fill</c> key.</param>
    /// <param name="border">The borders; <see langword="null"/> sends no <c>border</c> key.</param>
    /// <param name="numberFormat">The number format code; <see langword="null"/> sends no <c>numberFormat</c> key.</param>
    /// <param name="alignment">The alignment; <see langword="null"/> sends no <c>alignment</c> key.</param>
    /// <param name="protection">The cell protection; <see langword="null"/> sends no <c>protection</c> key.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate, or an object holds what JSON cannot write.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void Style(
        string name,
        JsonObject? font = null,
        JsonObject? fill = null,
        JsonObject? border = null,
        string? numberFormat = null,
        JsonObject? alignment = null,
        JsonObject? protection = null) =>
        OpLine.Send(handle, "style", writer =>
        {
            OpLine.Required(writer, "name", name);
            OpLine.Optional(writer, "font", font);
            OpLine.Optional(writer, "fill", fill);
            OpLine.Optional(writer, "border", border);
            OpLine.Optional(writer, "numberFormat", numberFormat);
            OpLine.Optional(writer, "alignment", alignment);
            OpLine.Optional(writer, "protection", protection);
        });
}
