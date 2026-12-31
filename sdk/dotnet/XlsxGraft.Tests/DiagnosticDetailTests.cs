// The Detail of a diagnostic: the whole of a message that quotes a text short,
// the engine's error.detail and what the package writes of its own
// (docs/sdk.md § The detail of an error).

using System.Text;
using System.Text.Json;

namespace XlsxGraft.Tests;

public sealed class DiagnosticDetailTests
{
    private const string Reason = "No such file or directory (os error 2)";

    private static readonly byte[] Bytes = Workbook.Xlsx(Workbook.Worksheet("Data", "<row r=\"7\"><c r=\"A7\"><v>1</v></c></row>"));

    [Fact]
    public void A_diagnostic_has_no_detail_when_none_is_given()
    {
        Assert.Null(new Diagnostic("io", "error", "m").Detail);
        Assert.Null(StatusDiagnostic.Of("io", "m").Detail);
        Assert.Null(StatusDiagnostic.For(3).Detail);
    }

    [Fact]
    public void A_diagnostic_compares_copies_and_shows_its_detail()
    {
        var without = new Diagnostic("io", "error", "m");
        var with = without with { Detail = "whole" };

        Assert.NotEqual(without, with);
        Assert.NotEqual(with, with with { Detail = "other" });
        Assert.Equal(with, without with { Detail = "whole" });
        Assert.Equal(with.GetHashCode(), (without with { Detail = "whole" }).GetHashCode());
        Assert.Equal("whole", (with with { Message = "n" }).Detail);
        Assert.Contains("Detail = whole,", with.ToString(), StringComparison.Ordinal);
    }

    [Fact]
    public void The_error_of_a_books_diagnostics_has_the_engines_detail_and_a_record_has_none()
    {
        var report = EngineDiagnostics.Call(Encoding.UTF8.GetBytes(
            """
            {"has_errors":true,"error":{"code":"io","message":"m","detail":"a\nwhole"},
             "diagnostics":[{"code":"part_denied","severity":"error","message":"m","args":{"detail":"x"},"location":{},"decidedBy":null,"fix":null}]}
            """));

        Assert.Equal("a\nwhole", report.Error?.Detail);
        Assert.Null(Assert.Single(report.Diagnostics).Detail);
    }

    [Fact]
    public void An_open_has_no_detail_for_a_path_its_message_holds_whole()
    {
        Assert.All(new[] { Missing(20), Missing(200) }, path =>
        {
            var errors = OpenErrors(path);

            Assert.Equal(OpenSentences(path), errors.Select(e => e.Message));
            Assert.All(errors, e => Assert.Null(e.Detail));
        });
    }

    [Fact]
    public void An_open_has_the_whole_sentence_for_a_path_its_message_cuts_or_takes_a_line_feed_from()
    {
        Assert.All(new[] { Missing(201), "/nowhere/a\nb" }, path =>
        {
            var errors = OpenErrors(path);

            Assert.Equal(OpenSentences(Echoed(path)), errors.Select(e => e.Message));
            Assert.Equal(OpenSentences(path), errors.Select(e => e.Detail));
        });
    }

    [Fact]
    public void A_book_does_not_keep_the_detail_of_the_failure_before()
    {
        var capi = new Capi(Library.Open(Repo.EngineLibrary, _ => null));
        var details = new[] { Missing(201), Missing(20) }.Select(path =>
        {
            var book = IntPtr.Zero;
            Assert.Equal(StatusDiagnostic.IO, capi.BookOpenPath(Encoding.UTF8.GetBytes(path), ref book));
            return capi.ErrorDetail();
        }).ToList();

        Assert.Equal([$"{Missing(201)}: {Reason}", null], details);
    }

    [Fact]
    public void A_thread_that_has_had_no_failure_is_lent_no_detail()
    {
        var library = Library.Open(Repo.EngineLibrary, _ => null);
        string? book = "not read";
        string? write = "not read";
        var thread = new Thread(() =>
        {
            book = new Capi(library).ErrorDetail();
            write = new WriteCall(library).ErrorDetail();
        });

        thread.Start();
        thread.Join();

        Assert.Null(book);
        Assert.Null(write);
    }

    [Fact]
    public void A_long_name_of_a_sheet_there_is_not_has_the_whole_sentence()
    {
        var name = new string('n', 201);
        var few = SheetErrors("Nope");
        var many = SheetErrors(name);

        Assert.All(few, e => Assert.Null(e.Detail));
        Assert.All(few, e => Assert.Equal("no sheet is named \"Nope\"", e.Message));
        Assert.All(many, e => Assert.Equal("no sheet is named \"" + new string('n', 200) + "…\"", e.Message));
        Assert.All(many, e => Assert.Equal($"no sheet is named \"{name}\"", e.Detail));
    }

    [Theory]
    [InlineData(20)]
    [InlineData(201)]
    public void A_file_the_package_reads_itself_has_the_whole_of_its_words_in_the_detail(int length)
    {
        var name = new string('x', length);

        var error = new Verifier(library: Repo.EngineLibrary).Verify($"/nowhere/\uD800{name}").Error;

        var shown = length == 20 ? new string('x', 20) + "'." : new string('x', 155) + "...";
        Assert.Equal(
            StatusDiagnostic.Of("io", "the file could not be read: Could not find a part of the path '/nowhere/ " + shown) with
            {
                Detail = $"the file could not be read: Could not find a part of the path '/nowhere/\uFFFD{name}'.",
            },
            error);
    }

    [Theory]
    [InlineData("")]
    [InlineData("a b")]
    [InlineData("表😀")]
    public void Quoting_has_no_detail_for_a_text_the_message_holds_whole(string text)
    {
        Assert.Equal(StatusDiagnostic.Of("io", $"<{text}>"), StatusDiagnostic.Quoting("io", text, Say));
    }

    [Fact]
    public void Quoting_has_no_detail_at_200_characters_and_the_whole_sentence_at_201()
    {
        var fits = new string('x', 200);
        var cut = fits + "y";

        Assert.Equal(StatusDiagnostic.Of("io", $"<{fits}>"), StatusDiagnostic.Quoting("io", fits, Say));
        Assert.Equal(
            StatusDiagnostic.Of("io", $"<{fits}...>") with { Detail = $"<{cut}>" },
            StatusDiagnostic.Quoting("io", cut, Say));
    }

    [Fact]
    public void Quoting_keeps_line_feeds_and_control_characters_in_the_detail_and_replaces_a_lone_surrogate()
    {
        Assert.Equal(
            StatusDiagnostic.Of("io", "<a b c >") with { Detail = "<a\nb\u001bc\uFFFD>" },
            StatusDiagnostic.Quoting("io", "a\nb\u001bc\uD800", Say));
    }

    [Fact]
    public void Quoting_any_text_gives_one_line_and_the_whole_as_valid_Unicode()
    {
        string[] alphabet = ["a", " ", "表", "😀", "\n", "\r", "\0", "\u001b", "\u2028", "\uD800", "\uDC00"];
        var state = 428u;
        int Next(int count)
        {
            state = unchecked((state * 1_664_525u) + 1_013_904_223u);
            return (int)((ulong)state * (ulong)count >> 32);
        }

        for (var i = 0; i < 500; i++)
        {
            var text = string.Concat(Enumerable.Range(0, Next(300)).Select(_ => alphabet[Next(alphabet.Length)]));
            var whole = Say(Encoding.UTF8.GetString(Encoding.UTF8.GetBytes(text)));

            var made = StatusDiagnostic.Quoting("io", text, Say);

            Assert.DoesNotContain('\n', made.Message);
            Assert.DoesNotContain('\r', made.Message);
            Assert.DoesNotContain('\u2028', made.Message);
            Assert.Equal(whole, made.Detail ?? made.Message);
            Assert.NotEqual(made.Message, made.Detail);
            Assert.NotNull(Capi.Utf8(made.Detail ?? made.Message));
            Assert.Equal(made.Detail, JsonSerializer.Deserialize<string>(JsonSerializer.Serialize(made.Detail)));
        }
    }

    [Theory]
    [InlineData("result")]
    [InlineData("diagnostics")]
    public void Diagnostics_unreadable_quotes_the_exception_and_has_no_detail(string what)
    {
        var long_ = "a\n" + new string('k', 300);

        var made = ReportErrors.Unreadable(new KeyNotFoundException(long_), what);

        Assert.Equal(
            new Diagnostic("diagnostics_unreadable", "error", $"the engine's {what} could not be read: a {new string('k', 198)}..."),
            made);
    }

    private static string Say(string text) => $"<{text}>";

    // A path of `length` characters in a directory there is not.
    private static string Missing(int length) => "/nowhere/" + new string('x', length - 9);

    // The engine's Echo of a path.
    private static string Echoed(string path)
    {
        var line = path.Replace("\n", string.Empty, StringComparison.Ordinal);
        return line.Length > 200 ? line[..200] + "…" : line;
    }

    // The io errors of an open: the C ABI's, and a result's of verify, tree,
    // describe-sheet and a write session.
    private static List<Diagnostic> OpenErrors(string path)
    {
        var book = XlsxReader.Open(path, Repo.EngineLibrary);
        book.Dispose();
        return
        [
            book.Result.Error!,
            new Verifier(library: Repo.EngineLibrary).Verify(path).Error!,
            new Viewer(Repo.EngineLibrary).Tree(path).Error!,
            new Viewer(Repo.EngineLibrary).DescribeSheet(path).Error!,
            new Writer(library: Repo.EngineLibrary).Open(path, "/nowhere/out.xlsx", _ => { }).Error!,
        ];
    }

    private static string[] OpenSentences(string path) =>
        [$"{path}: {Reason}", .. Enumerable.Repeat($"{path} could not be opened: {Reason}", 4)];

    // The error of reading, and of viewing, the sheet named `name`.
    private static List<Diagnostic> SheetErrors(string name)
    {
        var book = XlsxReader.OpenBytes(Bytes, Repo.EngineLibrary);
        using (book)
        {
            _ = book.Sheet(name).Rows().ToList();
        }

        return [book.Result.Error!, new Viewer(Repo.EngineLibrary).DescribeSheetBytes(Bytes, sheet: name).Error!];
    }
}
