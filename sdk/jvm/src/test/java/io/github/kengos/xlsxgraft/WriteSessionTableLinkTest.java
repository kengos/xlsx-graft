// The op methods addTable, autoFilter, hyperlink and note and their options: the lines they send,
// what the engine writes for them and how it refuses them.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import org.junit.jupiter.api.Test;

class WriteSessionTableLinkTest {

  private final WriteSpy spy = new WriteSpy();
  private final Writer writer = spy.writer();

  @Test
  void theTableAndLinkOpMethodsSendOneLineEach() {
    // The engine stops at the first op, as there is no sheet S; the lines are all held by then.
    writer.createBytes(
        session -> {
          session.autoFilter("S", "A1:B4");
          session.autoFilter("S", null);
          session.addTable("S", "Sales", "A1", Arrays.asList("Item", "Amount"));
          session.addTable(
              "S",
              "T",
              "A1",
              Collections.singletonList("a"),
              TableOptions.none().lastRow(4).tableStyle("none").filterButtons(false));
          session.hyperlink(
              "S", "A1", HyperlinkOptions.none().url("https://example.com/").tooltip("t"));
          session.hyperlink("S", "A2:B2", HyperlinkOptions.none().target("My Data", "B2"));
          session.hyperlink("S", "A3", HyperlinkOptions.none().definedName("Total"));
          session.note("S", "B2", "a\nb", "Kim");
        });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"autoFilter\",\"sheet\":\"S\",\"range\":\"A1:B4\"}",
            "{\"op\":\"autoFilter\",\"sheet\":\"S\",\"range\":null}",
            "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"Sales\",\"at\":\"A1\","
                + "\"columns\":[\"Item\",\"Amount\"]}",
            "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":[\"a\"],"
                + "\"lastRow\":4,\"tableStyle\":\"none\",\"filterButtons\":false}",
            "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A1\","
                + "\"url\":\"https://example.com/\",\"tooltip\":\"t\"}",
            "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A2:B2\","
                + "\"target\":{\"sheet\":\"My Data\",\"range\":\"B2\"}}",
            "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A3\",\"definedName\":\"Total\"}",
            "{\"op\":\"note\",\"sheet\":\"S\",\"at\":\"B2\",\"text\":\"a\\u000ab\",\"author\":\"Kim\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void aNullArgumentOrOptionIsLeftOutAndARequiredOneIsSentAsNull() {
    writer.createBytes(
        session -> {
          session.addTable(
              "S",
              "T",
              "A1",
              Arrays.asList("a", null),
              TableOptions.none().lastRow(null).tableStyle(null).filterButtons(null));
          session.addTable("S", "T", "A1", null);
          session.hyperlink(
              "S",
              "A1",
              HyperlinkOptions.none()
                  .url(null)
                  .target(null)
                  .target(null, null)
                  .definedName(null)
                  .tooltip(null));
          session.note("S", "B2", "x");
          session.note("S", "B2", "x", null);
        });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":[\"a\",null]}",
            "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":null}",
            "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A1\"}",
            "{\"op\":\"note\",\"sheet\":\"S\",\"at\":\"B2\",\"text\":\"x\"}",
            "{\"op\":\"note\",\"sheet\":\"S\",\"at\":\"B2\",\"text\":\"x\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void emptyAndZeroValuesAndEveryDestinationGivenAreSent() {
    writer.createBytes(
        session -> {
          session.addTable(
              "S",
              "T",
              "A1",
              Arrays.asList("a"),
              TableOptions.none().lastRow(0).tableStyle("").filterButtons(false));
          session.hyperlink(
              "S",
              "A1",
              HyperlinkOptions.none().url("").target("", "").definedName("").tooltip(""));
          session.note("S", "A1", "a", "");
        });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":[\"a\"],"
                + "\"lastRow\":0,\"tableStyle\":\"\",\"filterButtons\":false}",
            "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A1\","
                + "\"url\":\"\",\"target\":{\"sheet\":\"\",\"range\":\"\"},\"definedName\":\"\",\"tooltip\":\"\"}",
            "{\"op\":\"note\",\"sheet\":\"S\",\"at\":\"A1\",\"text\":\"a\",\"author\":\"\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void aNullForEveryRequiredArgumentIsSentAsNull() {
    writer.createBytes(
        session -> {
          session.addTable(null, null, null, null);
          // A null options throws, so the options with nothing given stand here.
          session.hyperlink(null, null, HyperlinkOptions.none());
          session.note(null, null, null);
        });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addTable\",\"sheet\":null,\"name\":null,\"at\":null,\"columns\":null}",
            "{\"op\":\"hyperlink\",\"sheet\":null,\"range\":null}",
            "{\"op\":\"note\",\"sheet\":null,\"at\":null,\"text\":null}",
            "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void eachMethodOfTheOptionsReturnsANewValueAndALaterCallReplacesOrRemovesAKey() {
    TableOptions first = TableOptions.none().lastRow(2);
    TableOptions replaced = first.lastRow(3).tableStyle("s").filterButtons(true);
    TableOptions removed = replaced.lastRow(null).filterButtons(null);
    HyperlinkOptions url = HyperlinkOptions.none().url("a").definedName("n");
    HyperlinkOptions sheetOnly = url.url("b").target("S").definedName(null);
    HyperlinkOptions noTarget = sheetOnly.target(null);
    HyperlinkOptions rangeOnly = noTarget.target(null, "B2");
    HyperlinkOptions sheetAlone = rangeOnly.target("S", null);
    HyperlinkOptions neither = sheetAlone.target(null, null);

    writer.createBytes(
        session -> {
          for (TableOptions options : Arrays.asList(first, replaced, removed)) {
            session.addTable("S", "T", "A1", Collections.singletonList("a"), options);
          }
          for (HyperlinkOptions options :
              Arrays.asList(url, sheetOnly, noTarget, rangeOnly, sheetAlone, neither)) {
            session.hyperlink("S", "A1", options);
          }
        });

    String table =
        "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":[\"a\"],";
    String link = "{\"op\":\"hyperlink\",\"sheet\":\"S\",\"range\":\"A1\",\"url\":";
    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            table + "\"lastRow\":2}",
            table + "\"lastRow\":3,\"tableStyle\":\"s\",\"filterButtons\":true}",
            table + "\"tableStyle\":\"s\"}",
            link + "\"a\",\"definedName\":\"n\"}",
            link + "\"b\",\"target\":{\"sheet\":\"S\"}}",
            link + "\"b\"}",
            link + "\"b\",\"target\":{\"sheet\":null,\"range\":\"B2\"}}",
            link + "\"b\",\"target\":{\"sheet\":\"S\"}}",
            link + "\"b\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void theColumnsAreReadWhenAddTableIsCalled() {
    List<String> columns = new ArrayList<>(Collections.singletonList("a"));

    writer.createBytes(
        session -> {
          session.addTable("S", "T", "A1", columns);
          columns.add("b");
        });

    assertEquals(
        "{\"op\":\"addTable\",\"sheet\":\"S\",\"name\":\"T\",\"at\":\"A1\",\"columns\":[\"a\"]}",
        spy.lines().get(1));
  }

  @Test
  void aCallOfAddTableWhoseColumnsThrowIsCounted() {
    Iterable<String> throwing =
        () -> {
          throw new UnsupportedOperationException();
        };

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              assertThrows(
                  UnsupportedOperationException.class,
                  () -> session.addTable("S", "T", "A1", throwing));
              session.addSheet("");
            });

    assertEquals(1, result.value().stop().call());
  }

  @Test
  void aNullOptionsThrows() {
    writer.createBytes(
        session -> {
          assertThrows(
              NullPointerException.class,
              () -> session.addTable("S", "T", "A1", Collections.singletonList("a"), null));
          assertThrows(NullPointerException.class, () -> session.hyperlink("S", "A1", null));
        });
  }

  @Test
  void theEngineWritesTheTableTheFilterTheLinksAndTheNote() throws IOException {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.addSheet("My Data");
              session.setDefinedName("Total", "'My Data'!$B$2");
              session.addTable("S", "Sales", "A1", Arrays.asList("Item", "Amount"));
              session.rows("S", Arrays.asList(new Object[] {"a", 1}, new Object[] {"b", 2}));
              session.autoFilter("S", "D1:E4");
              session.hyperlink(
                  "S", "G1", HyperlinkOptions.none().url("https://example.com/").tooltip("tip"));
              session.hyperlink("S", "G2:H2", HyperlinkOptions.none().target("My Data", "B2"));
              session.hyperlink("S", "G3", HyperlinkOptions.none().definedName("Total"));
              session.note("S", "B2", "a\nb", "Kim");
            });

    assertEquals(Collections.emptyList(), result.diagnostics());
    assertTrue(result.success());
    Map<String, String> parts = parts(result.value().workbook());
    String name = only(parts, part -> part.getValue().contains("<tableParts"));
    String sheet = parts.get(name);
    String table = parts.get(only(parts, part -> part.getKey().startsWith("xl/tables/")));
    String comments = parts.get(only(parts, part -> part.getKey().startsWith("xl/comments")));
    assertContains(table, "name=\"Sales\"");
    assertContains(table, "ref=\"A1:B3\"");
    assertContains(comments, "<author>Kim</author>");
    assertContains(comments, "ref=\"B2\"");
    assertContains(sheet, "<autoFilter ref=\"D1:E4\"");
    assertContains(sheet, "<hyperlink ref=\"G1\"");
    assertContains(sheet, "<hyperlink ref=\"G2:H2\"");
    assertContains(sheet, "<hyperlink ref=\"G3\"");
    assertContains(
        parts.get(name.replace("worksheets/", "worksheets/_rels/") + ".rels"),
        "Target=\"https://example.com/\"");

    Result<WriteOutput> removed =
        writer.openBytes(result.value().workbook(), session -> session.autoFilter("S", null));

    assertTrue(removed.success());
    assertFalse(parts(removed.value().workbook()).get(name).contains("<autoFilter"));
  }

  @Test
  void hyperlinkWithoutADestinationIsRefused() {
    assertRefused(
        session -> session.hyperlink("S", "A1", HyperlinkOptions.none()),
        map("reason", "required", "op", "hyperlink", "hint", "url"),
        "");
  }

  @Test
  void addTableWithoutAColumnIsRefused() {
    assertRefused(
        session -> session.addTable("S", "T", "A1", Collections.<String>emptyList()),
        map("reason", "out_of_range", "op", "addTable", "hint", "1 to 16384"),
        "/columns");
  }

  @Test
  void addTableWithATableStyleThatIsNoneInAnotherCaseIsRefused() {
    assertRefused(
        session ->
            session.addTable(
                "S",
                "T",
                "A1",
                Collections.singletonList("a"),
                TableOptions.none().tableStyle("None")),
        map("reason", "unknown_value", "op", "addTable", "hint", ""),
        "/tableStyle");
  }

  @Test
  void theOptionsHaveOnlyThePublicMethodsListed() {
    assertEquals(
        Arrays.asList(
            "public TableOptions TableOptions.filterButtons(java.lang.Boolean)",
            "public TableOptions TableOptions.lastRow(java.lang.Integer)",
            "public TableOptions TableOptions.tableStyle(java.lang.String)",
            "public static TableOptions TableOptions.none()"),
        WriteOutputs.publicMethods(TableOptions.class));
    assertEquals(
        Arrays.asList(
            "public HyperlinkOptions HyperlinkOptions.definedName(java.lang.String)",
            "public HyperlinkOptions HyperlinkOptions.target(java.lang.String)",
            "public HyperlinkOptions HyperlinkOptions.target(java.lang.String,java.lang.String)",
            "public HyperlinkOptions HyperlinkOptions.tooltip(java.lang.String)",
            "public HyperlinkOptions HyperlinkOptions.url(java.lang.String)",
            "public static HyperlinkOptions HyperlinkOptions.none()"),
        WriteOutputs.publicMethods(HyperlinkOptions.class));
  }

  // Runs `op` after an addSheet of S, and checks that the engine refused it as op_invalid.
  private void assertRefused(
      java.util.function.Consumer<WriteSession> op, Map<String, Object> args, String pointer) {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              op.accept(session);
            });

    assertFalse(result.success());
    assertNull(result.error());
    assertEquals(1, result.diagnostics().size());
    Diagnostic diagnostic = result.diagnostics().get(0);
    assertEquals("op_invalid", diagnostic.code());
    assertEquals(args, diagnostic.args());
    assertEquals(map("line", 3L, "pointer", pointer), diagnostic.location());
    assertEquals(1, result.value().stop().call());
    assertNull(result.value().stop().item());
  }

  private static void assertContains(String text, String part) {
    assertTrue(text.contains(part), () -> part + " is not in " + text);
  }

  // The name of the one part that `test` takes.
  private static String only(
      Map<String, String> parts, java.util.function.Predicate<Map.Entry<String, String>> test) {
    List<String> names = new ArrayList<>();
    for (Map.Entry<String, String> part : parts.entrySet()) {
      if (test.test(part)) {
        names.add(part.getKey());
      }
    }
    assertEquals(1, names.size(), names::toString);
    return names.get(0);
  }

  private static Map<String, String> parts(byte[] workbook) throws IOException {
    Map<String, String> parts = new LinkedHashMap<>();
    try (ZipInputStream zip = new ZipInputStream(new ByteArrayInputStream(workbook))) {
      for (ZipEntry entry = zip.getNextEntry(); entry != null; entry = zip.getNextEntry()) {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        for (int read = zip.read(buffer); read > 0; read = zip.read(buffer)) {
          bytes.write(buffer, 0, read);
        }
        parts.put(entry.getName(), new String(bytes.toByteArray(), StandardCharsets.UTF_8));
      }
    }
    return parts;
  }
}
