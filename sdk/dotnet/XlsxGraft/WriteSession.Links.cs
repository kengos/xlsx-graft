// The op methods of the ops of the engine's reference page write-ops-links: a
// link and a note.

using System.Diagnostics.CodeAnalysis;
using System.Text.Json.Nodes;

namespace XlsxGraft;

public sealed partial class WriteSession
{
    /// <summary>Adds a link to a cell or a range, or replaces the link of the same range (<c>hyperlink</c>).</summary>
    /// <remarks>
    /// Give one of <paramref name="url"/>, <paramref name="target"/> and
    /// <paramref name="definedName"/>; the engine refuses none and more than
    /// one. The op writes no text and no format: write the cell's text with
    /// <see cref="Cell"/>. A link that shares a cell with another and has not
    /// the same range is refused when the workbook is saved
    /// (<c>hyperlink_overlap</c>).
    /// </remarks>
    /// <param name="sheet">The sheet.</param>
    /// <param name="range">The cell or the range that has the link, such as <c>A1</c>.</param>
    /// <param name="url">An <c>http://</c>, <c>https://</c> or <c>mailto:</c> address; <see langword="null"/> sends no <c>url</c> key.</param>
    /// <param name="target">Cells of the workbook, with the key <c>sheet</c> and, optionally, <c>range</c> (<c>A1</c> when left out), its keys sent in camelCase; <see langword="null"/> sends no <c>target</c> key.</param>
    /// <param name="definedName">A defined name of the workbook or of the sheet of the link; <see langword="null"/> sends no <c>definedName</c> key.</param>
    /// <param name="tooltip">What is shown when the pointer is over the link; <see langword="null"/> sends no <c>tooltip</c> key.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate, or <paramref name="target"/> holds what JSON cannot write.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    [SuppressMessage("Design", "CA1054:URI-like parameters should not be strings", Justification = "The op's url is sent as given, and the engine checks it; a System.Uri would rewrite it.")]
    public void Hyperlink(
        string sheet,
        string range,
        string? url = null,
        JsonObject? target = null,
        string? definedName = null,
        string? tooltip = null) =>
        OpLine.Send(handle, "hyperlink", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "range", range);
            OpLine.Optional(writer, "url", url);
            OpLine.Optional(writer, "target", target);
            OpLine.Optional(writer, "definedName", definedName);
            OpLine.Optional(writer, "tooltip", tooltip);
        });

    /// <summary>Adds a note to a cell, or replaces the cell's note (<c>note</c>).</summary>
    /// <param name="sheet">The sheet.</param>
    /// <param name="at">The cell, such as <c>B2</c>.</param>
    /// <param name="text">The note's text, with <c>\n</c> for a line break.</param>
    /// <param name="author">Who wrote it; <see langword="null"/> sends no <c>author</c> key.</param>
    /// <exception cref="ArgumentException">A string holds a lone surrogate.</exception>
    /// <exception cref="ObjectDisposedException"><c>build</c> has returned.</exception>
    public void Note(string sheet, string at, string text, string? author = null) =>
        OpLine.Send(handle, "note", writer =>
        {
            OpLine.Required(writer, "sheet", sheet);
            OpLine.Required(writer, "at", at);
            OpLine.Required(writer, "text", text);
            OpLine.Optional(writer, "author", author);
        });
}
