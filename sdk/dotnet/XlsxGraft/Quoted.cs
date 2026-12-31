// How a message of an exception or of a diagnostic quotes text this package did
// not write, such as the message of an exception of the framework, which can
// hold a key of the caller's: on one line, without control characters, and cut
// (Of). Whole gives all of such a text as valid Unicode, for a diagnostic's
// Detail.

using System.Buffers;
using System.Globalization;
using System.Text;

namespace XlsxGraft;

internal static class Quoted
{
    /// <summary>How much of a text a message quotes, in code points.</summary>
    private const int Limit = 200;

    /// <summary>
    /// <paramref name="text"/> with each run of the characters of the general
    /// category C (control, format, private-use, unassigned and a lone
    /// surrogate) and of line and paragraph separators as one space, then its
    /// start and <c>...</c> when that is longer than 200 code points. The cut is
    /// never through a code point.
    /// </summary>
    /// <param name="text">The text.</param>
    internal static string Of(string text)
    {
        var quoted = new StringBuilder();
        var count = 0;
        var inRun = false;
        for (var index = 0; index < text.Length;)
        {
            var whole = Rune.DecodeFromUtf16(text.AsSpan(index), out var rune, out var length) == OperationStatus.Done;
            var hidden = !whole || Hidden(rune);
            if (!(hidden && inRun))
            {
                if (count == Limit)
                {
                    return quoted.Append("...").ToString();
                }

                if (hidden)
                {
                    quoted.Append(' ');
                }
                else
                {
                    quoted.Append(text.AsSpan(index, length));
                }

                count++;
            }

            inRun = hidden;
            index += length;
        }

        return quoted.ToString();
    }

    /// <summary>All of <paramref name="text"/>, a lone surrogate replaced by U+FFFD.</summary>
    /// <param name="text">The text.</param>
    internal static string Whole(string text) => Encoding.UTF8.GetString(Encoding.UTF8.GetBytes(text));

    private static bool Hidden(Rune rune) => Rune.GetUnicodeCategory(rune) is
        UnicodeCategory.Control or UnicodeCategory.Format or UnicodeCategory.PrivateUse or UnicodeCategory.OtherNotAssigned
        or UnicodeCategory.LineSeparator or UnicodeCategory.ParagraphSeparator;
}
