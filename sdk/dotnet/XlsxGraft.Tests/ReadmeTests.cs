// The code of the ```csharp blocks of README.md § Writing a workbook is
// compiled and run by script/CheckInstalledPackage from ReadmeWriting.cs, not
// from the README, so this test checks that each block and its marked region
// of ReadmeWriting.cs have equal lines.

namespace XlsxGraft.Tests;

public sealed class ReadmeTests
{
    /// <summary>
    /// Checks that the non-empty lines, trimmed, of each of the three
    /// <c>```csharp</c> blocks of sdk/dotnet/README.md § Writing a workbook
    /// equal, in the same order, the non-empty lines, trimmed, between the
    /// comments <c>// Begin: ... code block N</c> and
    /// <c>// End: ... code block N</c> of
    /// script/CheckInstalledPackage/ReadmeWriting.cs. The test fails when a
    /// block has a line that its region lacks, or a region has a line that
    /// its block lacks. The <c>using</c> lines at the start of block 1 are
    /// compared with the <c>using</c> lines above the <c>namespace</c> line
    /// of ReadmeWriting.cs.
    /// </summary>
    [Fact]
    public void Every_code_block_of_Writing_a_workbook_equals_its_region_of_ReadmeWriting()
    {
        var sdk = Path.Combine(Repo.Root, "sdk", "dotnet");
        var blocks = CSharpBlocks(File.ReadLines(Path.Combine(sdk, "README.md")), "## Writing a workbook");
        var code = File.ReadLines(Path.Combine(sdk, "script", "CheckInstalledPackage", "ReadmeWriting.cs"))
            .Select(line => line.Trim())
            .ToList();

        Assert.Equal(3, blocks.Count);

        var usings = blocks[0].TakeWhile(IsUsing).ToList();
        Assert.Equal(usings, code.TakeWhile(line => !line.StartsWith("namespace ", StringComparison.Ordinal)).Where(IsUsing));
        Assert.Equal(blocks[0].Skip(usings.Count), Region(code, 1));
        Assert.Equal(blocks[1], Region(code, 2));
        Assert.Equal(blocks[2], Region(code, 3));
    }

    private static bool IsUsing(string line)
    {
        return line.StartsWith("using ", StringComparison.Ordinal);
    }

    // The non-empty lines of `code` between the "Begin" and "End" comments of
    // the README code block `number`. Both comments must be in `code`.
    private static List<string> Region(List<string> code, int number)
    {
        var begin = $"// Begin: README.md § Writing a workbook, code block {number}";
        var end = $"// End: README.md § Writing a workbook, code block {number}";
        Assert.Contains(begin, code);
        Assert.Contains(end, code);

        return code
            .SkipWhile(line => line != begin)
            .Skip(1)
            .TakeWhile(line => line != end)
            .Where(line => line.Length > 0)
            .ToList();
    }

    // The ```csharp blocks from the line `heading` to the next `## ` line, each
    // as its non-empty lines, trimmed.
    private static List<List<string>> CSharpBlocks(IEnumerable<string> readme, string heading)
    {
        var section = readme
            .SkipWhile(line => line != heading)
            .Skip(1)
            .TakeWhile(line => !line.StartsWith("## ", StringComparison.Ordinal));

        var blocks = new List<List<string>>();
        List<string>? block = null;
        foreach (var line in section.Select(line => line.Trim()))
        {
            if (block is null)
            {
                if (line == "```csharp")
                {
                    block = [];
                }
            }
            else if (line == "```")
            {
                blocks.Add(block);
                block = null;
            }
            else if (line.Length > 0)
            {
                block.Add(line);
            }
        }

        return blocks;
    }
}
