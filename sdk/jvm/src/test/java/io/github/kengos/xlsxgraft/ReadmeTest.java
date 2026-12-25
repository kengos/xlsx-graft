// The code of the ```java blocks of README.md § Writing a workbook is compiled
// and run by script/check-installed-jar from its ReadmeWriting.java, not from
// the README, so this test checks that each block and its marked region of
// ReadmeWriting.java have equal lines.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import org.junit.jupiter.api.Test;

class ReadmeTest {

  private static final Path SDK = Repo.ROOT.resolve("sdk/jvm");

  // The import lines at the start of each block are compared, all blocks
  // together and sorted, with the import lines of ReadmeWriting.java. The
  // other non-empty lines of block N, trimmed, are compared in order with the
  // lines between the "Begin" and "End" comments of block N. Each import line
  // must be in the first block whose other lines name the imported class.
  @Test
  void everyCodeBlockOfWritingAWorkbookEqualsItsRegionOfReadmeWriting() throws IOException {
    List<List<String>> blocks = javaBlocks(lines("README.md"), "## Writing a workbook");
    List<String> code =
        lines("script/check-installed-jar/src/main/java/ReadmeWriting.java").stream()
            .map(String::trim)
            .collect(Collectors.toList());

    assertEquals(4, blocks.size());

    List<String> imports = new ArrayList<>();
    List<List<String>> bodies = new ArrayList<>();
    for (int i = 0; i < blocks.size(); i++) {
      List<String> block = blocks.get(i);
      int end = 0;
      while (end < block.size() && isImport(block.get(end))) {
        end++;
      }
      List<String> body = block.subList(end, block.size());
      assertEquals(body, region(code, i + 1), "code block " + (i + 1));
      bodies.add(body);
      for (String line : block.subList(0, end)) {
        assertFirstUse(line, bodies);
        imports.add(line);
      }
    }

    Collections.sort(imports);
    assertEquals(
        imports,
        code.stream().filter(ReadmeTest::isImport).sorted().collect(Collectors.toList()),
        "import lines");
  }

  private static List<String> lines(String file) throws IOException {
    return Files.readAllLines(SDK.resolve(file), StandardCharsets.UTF_8);
  }

  private static boolean isImport(String line) {
    return line.startsWith("import ");
  }

  // Checks that the class `importLine` imports is named, as a whole word, in
  // the last of `bodies` (the block that holds the import) and in none before.
  private static void assertFirstUse(String importLine, List<List<String>> bodies) {
    String name = importLine.substring(importLine.lastIndexOf('.') + 1).replace(";", "");
    Pattern word = Pattern.compile("\\b" + Pattern.quote(name) + "\\b");
    int holder = bodies.size();
    for (int number = 1; number <= holder; number++) {
      boolean named = bodies.get(number - 1).stream().anyMatch(line -> word.matcher(line).find());
      String message = "code block " + holder + " has `" + importLine + "`";
      if (number < holder) {
        assertFalse(named, message + ", but code block " + number + " already names " + name);
      } else {
        assertTrue(named, message + " and no use of " + name);
      }
    }
  }

  // The non-empty lines of `code` between the "Begin" and "End" comments of
  // the README code block `number`. Both comments must be in `code`.
  private static List<String> region(List<String> code, int number) {
    String begin = "// Begin: README.md § Writing a workbook, code block " + number;
    String end = "// End: README.md § Writing a workbook, code block " + number;
    int from = code.indexOf(begin);
    int to = code.indexOf(end);
    assertTrue(from >= 0, "ReadmeWriting.java has no line " + begin);
    assertTrue(to > from, "ReadmeWriting.java has no line " + end + " after its Begin line");

    return code.subList(from + 1, to).stream()
        .filter(line -> !line.isEmpty())
        .collect(Collectors.toList());
  }

  // The ```java blocks from the line `heading` to the next `## ` line, each as
  // its non-empty lines, trimmed. Every fence in that section must open a
  // ```java or a ```text block, and every block must be closed.
  private static List<List<String>> javaBlocks(List<String> readme, String heading) {
    int start = readme.indexOf(heading);
    assertTrue(start >= 0, "README.md has no line " + heading);

    List<List<String>> blocks = new ArrayList<>();
    String fence = null;
    List<String> block = new ArrayList<>();
    for (String raw : readme.subList(start + 1, readme.size())) {
      if (raw.startsWith("## ")) {
        break;
      }
      String line = raw.trim();
      if (fence == null) {
        if (line.startsWith("```")) {
          assertTrue(
              line.equals("```java") || line.equals("```text"),
              "a block of " + heading + " opens with " + line);
          fence = line;
          block = new ArrayList<>();
        }
      } else if (line.equals("```")) {
        if (fence.equals("```java")) {
          blocks.add(block);
        }
        fence = null;
      } else if (!line.isEmpty()) {
        block.add(line);
      }
    }
    assertNull(fence, "a block of " + heading + " is not closed");

    return blocks;
  }
}
