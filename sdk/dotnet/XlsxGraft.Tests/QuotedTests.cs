using System.Globalization;
using System.Text;

namespace XlsxGraft.Tests;

/// <summary><c>Quoted</c>, how a message quotes text of the framework: on one line, and cut.</summary>
public sealed class QuotedTests
{
    [Theory]
    [InlineData("a\u001bb")]
    [InlineData("a\r\n\tb")]
    [InlineData("a\u202Eb")]
    [InlineData("a\u200Db")]
    [InlineData("a\uE000b")]
    [InlineData("a\u0378b")]
    [InlineData("a\u2028b")]
    [InlineData("a\u2029b")]
    [InlineData("a\U000E0001b")]
    [InlineData("a\n\u202E\uE000\u2028\u2029b")]
    public void Of_writes_a_run_of_hidden_characters_as_one_space(string text)
    {
        Assert.Equal("a b", Quoted.Of(text));
    }

    // Not InlineData: a lone surrogate does not survive the serialization of a theory's data.
    [Fact]
    public void Of_writes_a_lone_surrogate_as_one_space()
    {
        string[] texts = ["a\uD800b", "a\uDC00b", "a\uDC00\uD800b", "a\n\uD800\u2028b"];

        Assert.All(texts, text => Assert.Equal("a b", Quoted.Of(text)));
        Assert.Equal("a ", Quoted.Of("a\uD800"));
        Assert.Equal(new string('x', 200) + "...", Quoted.Of(new string('x', 200) + "\uD800"));
    }

    [Theory]
    [InlineData("")]
    [InlineData("  a  b ")]
    [InlineData("\u00A0a\u3000")]
    [InlineData("表 é e\u0301 😀 'a' \"b\" ~1/0")]
    public void Of_leaves_a_plain_text_as_it_is(string text)
    {
        Assert.Equal(text, Quoted.Of(text));
    }

    [Fact]
    public void Of_cuts_after_200_characters_and_never_through_one()
    {
        var faces = string.Concat(Enumerable.Repeat("😀", 200));
        (string Text, string Quoted)[] cases =
        [
            (X(200), X(200)),
            (faces, faces),
            (X(201), X(200) + "..."),
            (faces + "😀", faces + "..."),
            (new string('表', 1000), new string('表', 200) + "..."),
            (X(199) + "😀", X(199) + "😀"),
            (X(199) + "😀y", X(199) + "😀..."),
            (X(199) + "e\u0301", X(199) + "e..."),
            (" " + X(199) + " ", " " + X(199) + "..."),
            ("a" + new string('\n', 300) + "b", "a b"),
            (string.Concat(Enumerable.Repeat("a\r\n", 150)), string.Concat(Enumerable.Repeat("a ", 100)) + "..."),
            (X(199) + "\n", X(199) + " "),
            (X(200) + "\n", X(200) + "..."),
        ];

        Assert.All(cases, one => Assert.Equal(one.Quoted, Quoted.Of(one.Text)));
    }

    [Fact]
    public void Of_any_text_is_one_line_of_at_most_203_characters_none_of_them_a_half()
    {
        string[] alphabet = ["a", " ", "表", "é", "😀", ".", "\n", "\r", "\0", "\u001b", "\u202E", "\u2028", "\uD800", "\uDC00"];

        Assert.All(Texts(alphabet), text =>
        {
            var quoted = Quoted.Of(text);
            var runes = quoted.EnumerateRunes().ToList();

            Assert.DoesNotContain(quoted.ToCharArray(), one => char.GetUnicodeCategory(one) is UnicodeCategory.Control or UnicodeCategory.Format or UnicodeCategory.LineSeparator);
            Assert.InRange(runes.Count, 0, 203);
            // A lone surrogate is enumerated as U+FFFD, which no text here holds.
            Assert.DoesNotContain(Rune.ReplacementChar, runes);
        });
    }

    [Fact]
    public void Of_a_plain_text_is_the_text_up_to_200_characters_and_its_start_beyond()
    {
        string[] alphabet = ["a", " ", "表", "é", "😀", "."];

        Assert.All(Texts(alphabet), text =>
        {
            var runes = text.EnumerateRunes().ToList();
            var expected = runes.Count <= 200 ? text : string.Concat(runes.Take(200)) + "...";

            Assert.Equal(expected, Quoted.Of(text));
        });
    }

    // The same 500 texts of up to 500 elements of the alphabet in every run.
    private static IEnumerable<string> Texts(string[] alphabet)
    {
        var state = 404u;
        int Next(int count)
        {
            state = unchecked((state * 1_664_525u) + 1_013_904_223u);
            return (int)((ulong)state * (ulong)count >> 32);
        }

        for (var i = 0; i < 500; i++)
        {
            var text = new StringBuilder();
            for (var length = Next(500); length > 0; length--)
            {
                text.Append(alphabet[Next(alphabet.Length)]);
            }

            yield return text.ToString();
        }
    }

    private static string X(int count) => new('x', count);
}
