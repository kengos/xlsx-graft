// The code of the three ```csharp blocks of ../../README.md § Writing a
// workbook. Program.cs runs the code against the installed package.
// XlsxGraft.Tests' ReadmeTests checks that the non-empty lines of each block,
// trimmed, equal the non-empty lines, trimmed, between that block's "Begin"
// and "End" comments in this file. The `using` lines of block 1 are the
// `using` lines at the top of this file, outside those comments.

using System.Text.Json.Nodes;
using XlsxGraft;

namespace CheckInstalledPackage;

internal static class ReadmeWriting
{
    internal static (Result<WriteOutput> Result, Writer Writer) Create()
    {
        // Begin: README.md § Writing a workbook, code block 1
        var writer = new Writer();
        var result = writer.Create(
            "out.xlsx",
            session =>
            {
                session.Style("Head", font: new JsonObject { ["bold"] = true });
                session.AddSheet("Report");
                session.Rows(
                    "Report",
                    [
                        new object?[] { Cell.String("Item", style: "Head"), Cell.String("Total", style: "Head") },
                        new object?[] { "a", 1 },
                        new object?[] { "b", 2 },
                    ],
                    columns: [new JsonObject { ["type"] = "string" }, new JsonObject { ["type"] = "number" }]);
                session.Cell("Report", "B4", Cell.Formula("SUM(B2:B3)", result: 3), style: "Head");
                session.FreezePanes("Report", rows: 1);
            },
            @default: new JsonObject { ["font"] = new JsonObject { ["name"] = "Yu Gothic", ["size"] = 11 }, ["rowHeight"] = 20 },
            modified: DateTimeOffset.UtcNow);
        Console.WriteLine(result.Success ? "saved" : "not saved");
        foreach (var d in result.Diagnostics)
        {
            Console.Error.WriteLine($"{d.Severity} {d.Code}: {d.Message}");
        }

        if (result.Error is { } error)
        {
            Console.Error.WriteLine($"{error.Code}: {error.Message}");
        }
        // End: README.md § Writing a workbook, code block 1

        return (result, writer);
    }

    internal static Result<WriteOutput> Open(Writer writer)
    {
        // Begin: README.md § Writing a workbook, code block 2
        var edited = writer.Open(
            "out.xlsx",
            "edited.xlsx",
            session =>
            {
                session.Style("Total", numberFormat: "#,##0");
                session.Cell("Report", "B2", 4200);
                session.StyleCell("Report", "B4", "Total");
            },
            modified: DateTimeOffset.UtcNow);
        // End: README.md § Writing a workbook, code block 2

        return edited;
    }

    internal static Result<WriteOutput> Link(Writer writer)
    {
        // Begin: README.md § Writing a workbook, code block 3
        var linked = writer.Create(
            "linked.xlsx",
            session =>
            {
                session.AddSheet("Report");
                session.AddTable("Report", "Sales", "A1", ["Item", "Total"]);
                session.Cell("Report", "D1", "Guide");
                session.Rows("Report", [new object?[] { "a", 1 }, new object?[] { "b", 2 }]);
                session.Hyperlink("Report", "D1", url: "https://example.com/guide");
                session.Note("Report", "B2", "Check this", author: "Kim");
            });
        // End: README.md § Writing a workbook, code block 3

        return linked;
    }
}
