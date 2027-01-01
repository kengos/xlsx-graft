// The op methods of WriteSession that write no rows, called through Writer's public methods with
// the real engine: the NDJSON lines the SDK sends and the result.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriteOutputs.assertRefused;
import static io.github.kengos.xlsxgraft.WriteOutputs.assertSaved;
import static io.github.kengos.xlsxgraft.WriteOutputs.error;
import static io.github.kengos.xlsxgraft.WriteOutputs.sheet;
import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.math.BigDecimal;
import java.nio.file.Files;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;

class WriteSessionOpsTest {

  private static final String SALT = "AAAAAAAAAAAAAAAAAAAAAA==";

  private final WriteSpy spy = new WriteSpy();
  private final Writer writer = spy.writer();

  @Test
  void theWorkbookOpMethodsSendOneLineEach() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("Sheet1");
              session.addSheet("Data", 2);
              session.renameSheet("Data", "Other");
              session.moveSheet("Other", 1);
              session.setSheetState("Other", "hidden");
              session.activateSheet("Sheet1");
              session.setDefinedName("Total", "Sheet1!$A$1");
              session.setDefinedName("Local", "1", "Sheet1");
              session.removeDefinedName("Total");
              session.removeDefinedName("Local", "Sheet1");
              session.style(
                  "All",
                  StyleFormat.none()
                      .font(map("name", "Arial", "vertical_align", "superscript"))
                      .fill(map("pattern", "solid", "foreground", "#FF0000"))
                      .border(map("left", map("style", "thin"), "diagonal_up", true))
                      .numberFormat("0.00")
                      .alignment(map("wrap_text", true))
                      .protection(map("locked", true)));
              session.style("Plain", StyleFormat.none());
              session.deleteSheet("Other");
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"Sheet1\"}",
            "{\"op\":\"addSheet\",\"name\":\"Data\",\"position\":2}",
            "{\"op\":\"renameSheet\",\"sheet\":\"Data\",\"name\":\"Other\"}",
            "{\"op\":\"moveSheet\",\"sheet\":\"Other\",\"position\":1}",
            "{\"op\":\"setSheetState\",\"sheet\":\"Other\",\"state\":\"hidden\"}",
            "{\"op\":\"activateSheet\",\"sheet\":\"Sheet1\"}",
            "{\"op\":\"setDefinedName\",\"name\":\"Total\",\"formula\":\"Sheet1!$A$1\"}",
            "{\"op\":\"setDefinedName\",\"name\":\"Local\",\"formula\":\"1\",\"scope\":\"Sheet1\"}",
            "{\"op\":\"removeDefinedName\",\"name\":\"Total\"}",
            "{\"op\":\"removeDefinedName\",\"name\":\"Local\",\"scope\":\"Sheet1\"}",
            "{\"op\":\"style\",\"name\":\"All\","
                + "\"font\":{\"name\":\"Arial\",\"verticalAlign\":\"superscript\"},"
                + "\"fill\":{\"pattern\":\"solid\",\"foreground\":\"#FF0000\"},"
                + "\"border\":{\"left\":{\"style\":\"thin\"},\"diagonalUp\":true},"
                + "\"numberFormat\":\"0.00\",\"alignment\":{\"wrapText\":true},"
                + "\"protection\":{\"locked\":true}}",
            "{\"op\":\"style\",\"name\":\"Plain\"}",
            "{\"op\":\"deleteSheet\",\"sheet\":\"Other\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(result, Collections.singletonList(sheet("Sheet1", true, null, null, null)), 1, 0);
  }

  @Test
  void theContentOpMethodsSendOneLineEachToASheetTheSessionAdded() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.style("Bold", StyleFormat.none().font(map("bold", true)));
              session.cell("S", "A2", 5);
              session.cell("S", "B2", "x", "Bold");
              session.cell("S", "C2", null, "Bold");
              session.cell("S", "D2", LocalDate.of(2026, 12, 15));
              session.cell("S", "E2", Cell.formula("1+1"));
              session.styleCell("S", "F2", "Bold");
              session.merge("S", "D3:E3");
              session.columnWidth("S", "A:B", 20);
              session.freezePanes("S", 1, 0);
              session.protectSheet("S");
              session.protectSheet(
                  "S",
                  ProtectOptions.none()
                      .password("p")
                      .salt(SALT)
                      .spinCount(1)
                      .allow(map("format_cells", true)));
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"style\",\"name\":\"Bold\",\"font\":{\"bold\":true}}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A2\",\"value\":5}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"B2\",\"value\":\"x\",\"style\":\"Bold\"}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"C2\",\"value\":null,\"style\":\"Bold\"}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"D2\",\"date\":\"2026-12-15\"}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"E2\",\"formula\":\"1+1\"}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"F2\",\"style\":\"Bold\"}",
            "{\"op\":\"merge\",\"sheet\":\"S\",\"range\":\"D3:E3\"}",
            "{\"op\":\"columnWidth\",\"sheet\":\"S\",\"columns\":\"A:B\",\"width\":20}",
            "{\"op\":\"freezePanes\",\"sheet\":\"S\",\"rows\":1,\"columns\":0}",
            "{\"op\":\"protectSheet\",\"sheet\":\"S\"}",
            "{\"op\":\"protectSheet\",\"sheet\":\"S\",\"password\":\"p\","
                + "\"salt\":\"AAAAAAAAAAAAAAAAAAAAAA==\",\"spinCount\":1,"
                + "\"allow\":{\"formatCells\":true}}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(result, Collections.singletonList(sheet("S", true, 2, 2, null)), 2, 1);
  }

  @Test
  void theContentOpMethodsSendOneLineEachToASheetTheWorkbookHad() throws IOException {
    Result<WriteOutput> result =
        writer.openBytes(
            merged(),
            session -> {
              session.style("Bold", StyleFormat.none().font(map("bold", true)));
              session.unmerge("Sheet1", "A1:C1");
              session.merge("Sheet1", "A1:C1", true);
              session.rowHeight("Sheet1", 2, 30);
              session.rowHeight("Sheet1", 4, null);
              session.columnWidth("Sheet1", "C", null);
              session.cell("Sheet1", "B2", "x", "Bold", true);
              session.styleCell("Sheet1", "C2", "Bold", false);
              session.freezePanes("Sheet1", null, null);
              session.unprotectSheet("Sheet1");
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"open\"}",
            "{\"op\":\"style\",\"name\":\"Bold\",\"font\":{\"bold\":true}}",
            "{\"op\":\"unmerge\",\"sheet\":\"Sheet1\",\"range\":\"A1:C1\"}",
            "{\"op\":\"merge\",\"sheet\":\"Sheet1\",\"range\":\"A1:C1\",\"clearValues\":true}",
            "{\"op\":\"rowHeight\",\"sheet\":\"Sheet1\",\"row\":2,\"height\":30}",
            "{\"op\":\"rowHeight\",\"sheet\":\"Sheet1\",\"row\":4,\"height\":null}",
            "{\"op\":\"columnWidth\",\"sheet\":\"Sheet1\",\"columns\":\"C\",\"width\":null}",
            "{\"op\":\"cell\",\"sheet\":\"Sheet1\",\"at\":\"B2\",\"value\":\"x\",\"style\":\"Bold\","
                + "\"replaceFormat\":true}",
            "{\"op\":\"cell\",\"sheet\":\"Sheet1\",\"at\":\"C2\",\"style\":\"Bold\","
                + "\"replaceFormat\":false}",
            "{\"op\":\"freezePanes\",\"sheet\":\"Sheet1\"}",
            "{\"op\":\"unprotectSheet\",\"sheet\":\"Sheet1\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(result, Collections.singletonList(sheet("Sheet1", false, null, null, null)), 5, 1);
  }

  @Test
  void anOptionalArgumentThatIsNullIsNotSent() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S", null);
              session.setDefinedName("N", "1", null);
              session.removeDefinedName("N", null);
              session.style("Plain", StyleFormat.none().font(null).numberFormat(null));
              session.cell("S", "A1", 1, null);
              session.cell("S", "B1", 2, null, null);
              session.styleCell("S", "C1", "Plain", null);
              session.merge("S", "A2:B2", null);
              session.protectSheet("S", ProtectOptions.none().password(null));
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"setDefinedName\",\"name\":\"N\",\"formula\":\"1\"}",
            "{\"op\":\"removeDefinedName\",\"name\":\"N\"}",
            "{\"op\":\"style\",\"name\":\"Plain\"}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A1\",\"value\":1}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"B1\",\"value\":2}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"C1\",\"style\":\"Plain\"}",
            "{\"op\":\"merge\",\"sheet\":\"S\",\"range\":\"A2:B2\"}",
            "{\"op\":\"protectSheet\",\"sheet\":\"S\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(result, Collections.singletonList(sheet("S", true, 1, 1, null)), 1, 0);
  }

  @Test
  void aRequiredArgumentThatIsNullIsSentAsNull() {
    Result<WriteOutput> result = writer.createBytes(session -> session.renameSheet(null, "A"));

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"renameSheet\",\"sheet\":null,\"name\":\"A\"}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op has a value that is not a string",
            map("reason", "wrong_type", "op", "renameSheet", "hint", "a string"),
            map("line", 2L, "pointer", "/sheet")),
        0);
  }

  @Test
  void aStyleOfStyleCellThatIsNullIsSentAsNull() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.styleCell("S", "A1", null);
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A1\",\"style\":null}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op has a value that is not string",
            map("reason", "wrong_type", "op", "cell", "hint", "string"),
            map("line", 3L, "pointer", "")),
        1);
  }

  @Test
  void aNullFormatOrOptionsAndARefusedValueThrowAndCountAsCalls() {
    List<String> thrown = new ArrayList<>();

    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              thrown.add(
                  assertThrows(NullPointerException.class, () -> session.style("A", null))
                      .getMessage());
              thrown.add(
                  assertThrows(NullPointerException.class, () -> session.protectSheet("S", null))
                      .getMessage());
              thrown.add(
                  assertThrows(
                          IllegalArgumentException.class,
                          () -> session.cell("S", "B1", BigDecimal.ONE))
                      .getMessage());
              session.styleCell("S", "A1", "Missing");
              session.addSheet("T");
            });

    assertEquals(
        Arrays.asList(
            "format",
            "options",
            "`value` (cell B1 of the sheet S) is a java.math.BigDecimal; give value.doubleValue(),"
                + " which rounds a number of more than 15 digits, or, as the whole cell,"
                + " Cell.string(value.toPlainString()), which keeps every digit as text"),
        thrown);
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op names a style that no earlier `style` op declared",
            map("reason", "style_undeclared", "op", "cell", "hint", ""),
            map("line", 3L, "pointer", "/style")),
        4);
  }

  @Test
  void cellRefusesAMapWithAKeyTheCellOpSetsAndAStyleGivenBothInTheMapAndAsTheArgument() {
    List<String> thrown = new ArrayList<>();

    writer.createBytes(
        session -> {
          session.addSheet("S");
          for (String key : Arrays.asList("op", "sheet", "at")) {
            thrown.add(
                assertThrows(
                        IllegalArgumentException.class,
                        () -> session.cell("S", "A1", map(key, "x")))
                    .getMessage());
          }
          thrown.add(
              assertThrows(
                      IllegalArgumentException.class,
                      () -> session.cell("S", "A1", map("style", "A"), "B"))
                  .getMessage());
        });

    assertEquals(
        Arrays.asList(
            "`value` (cell A1 of the sheet S) is a Map with the key op, which the cell op sets",
            "`value` (cell A1 of the sheet S) is a Map with the key sheet, which the cell op sets",
            "`value` (cell A1 of the sheet S) is a Map with the key at, which the cell op sets",
            "`value` (cell A1 of the sheet S) is a Map with the key style and the style argument is"
                + " given too; give only one of them"),
        thrown);
    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void
      columnWidthAndRowHeightRefuseNaNInfinityAndABigDecimalAndAddSheetRefusesAnUnpairedSurrogate() {
    List<String> thrown = new ArrayList<>();

    writer.createBytes(
        session -> {
          session.addSheet("S");
          for (Runnable call :
              Arrays.<Runnable>asList(
                  () -> session.columnWidth("S", "A", Double.NaN),
                  () -> session.columnWidth("S", "A", Float.POSITIVE_INFINITY),
                  () -> session.columnWidth("S", "A", BigDecimal.TEN),
                  () -> session.rowHeight("S", 1, Double.NEGATIVE_INFINITY),
                  () -> session.rowHeight("S", 1, Float.NaN),
                  () -> session.rowHeight("S", 1, BigDecimal.TEN),
                  () -> session.addSheet("\uD800"))) {
            thrown.add(assertThrows(IllegalArgumentException.class, call::run).getMessage());
          }
        });

    assertEquals(
        Arrays.asList(
            "`width` is NaN or infinite",
            "`width` is NaN or infinite",
            "`width` is a java.math.BigDecimal; give a Byte, Short, Integer, Long, Float or Double,"
                + " such as width.doubleValue()",
            "`height` is NaN or infinite",
            "`height` is NaN or infinite",
            "`height` is a java.math.BigDecimal; give a Byte, Short, Integer, Long, Float or Double,"
                + " such as height.doubleValue()",
            "the op, a rule or the font name holds text that cannot be encoded as UTF-8 (an"
                + " unpaired surrogate)"),
        thrown);
    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}", "{\"op\":\"addSheet\",\"name\":\"S\"}", "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void theReplaceFormatArgumentFalseIsSentInPlaceOfTheKeyOfTheCellMap() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.style("Bold", StyleFormat.none().font(map("bold", true)));
              session.cell(
                  "S",
                  "A1",
                  map("string", "x", "style", "Bold", "replace_format", true),
                  null,
                  false);
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"style\",\"name\":\"Bold\",\"font\":{\"bold\":true}}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A1\",\"string\":\"x\",\"style\":\"Bold\","
                + "\"replaceFormat\":false}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertSaved(result, Collections.singletonList(sheet("S", true, 1, 1, null)), 2, 1);
  }

  @Test
  void
      theReplaceFormatArgumentTrueIsSentInPlaceOfTheKeyOfTheCellMapAndTheEngineRefusesItOnAnAddedSheet() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.addSheet("S");
              session.style("Bold", StyleFormat.none().font(map("bold", true)));
              session.cell(
                  "S",
                  "A1",
                  map("string", "x", "style", "Bold", "replace_format", false),
                  null,
                  true);
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"style\",\"name\":\"Bold\",\"font\":{\"bold\":true}}",
            "{\"op\":\"cell\",\"sheet\":\"S\",\"at\":\"A1\",\"string\":\"x\",\"style\":\"Bold\","
                + "\"replaceFormat\":true}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertRefused(
        result,
        error(
            "op_refused",
            "`replaceFormat` replaces a cell format the workbook has, and a sheet the session added"
                + " has none",
            map("reason", "format_replace_on_added_sheet", "op", "cell", "hint", ""),
            map("line", 4L, "pointer", "/replaceFormat")),
        2);
  }

  @Test
  void onceTheSessionHasStoppedTheOpMethodsSendNothing() {
    Result<WriteOutput> result =
        writer.createBytes(
            session -> {
              session.rawOp(map("op", "addSheet"));
              assertTrue(session.stopped());

              session.addSheet("A");
              session.addSheet("A", 1);
              session.renameSheet("A", "B");
              session.deleteSheet("A");
              session.moveSheet("A", 1);
              session.setSheetState("A", "hidden");
              session.activateSheet("A");
              session.setDefinedName("N", "1");
              session.setDefinedName("N", "1", "A");
              session.removeDefinedName("N");
              session.removeDefinedName("N", "A");
              session.style("S", StyleFormat.none());
              session.cell("A", "A1", 1);
              session.cell("A", "A1", 1, "S");
              session.cell("A", "A1", 1, "S", true);
              session.styleCell("A", "A1", "S");
              session.styleCell("A", "A1", "S", true);
              session.merge("A", "A1:B1");
              session.merge("A", "A1:B1", true);
              session.unmerge("A", "A1:B1");
              session.columnWidth("A", "A", 1);
              session.rowHeight("A", 1, 1);
              session.freezePanes("A", 1, 1);
              session.protectSheet("A");
              session.protectSheet("A", ProtectOptions.none());
              session.unprotectSheet("A");
              session.addTable("A", "T", "A1", Collections.singletonList("a"));
              session.addTable("A", "T", "A1", Collections.singletonList("a"), TableOptions.none());
              session.autoFilter("A", "A1:B1");
              session.hyperlink("A", "A1", HyperlinkOptions.none());
              session.note("A", "A1", "x");
              session.note("A", "A1", "x", "Kim");
            });

    assertEquals(Arrays.asList("{\"op\":\"create\"}", "{\"op\":\"addSheet\"}"), spy.lines());
    assertRefused(
        result,
        error(
            "op_invalid",
            "the op has no `name`",
            map("reason", "required", "op", "addSheet", "hint", "name"),
            map("line", 2L, "pointer", "")),
        0);
  }

  @Test
  void anOpMethodCalledAfterBuildReturnedThrowsIllegalState() {
    List<WriteSession> kept = new ArrayList<>();
    writer.createBytes(
        session -> {
          session.addSheet("S");
          kept.add(session);
        });
    WriteSession session = kept.get(0);
    List<String> thrown = new ArrayList<>();

    for (Runnable call :
        Arrays.<Runnable>asList(
            () -> session.addSheet("A"),
            () -> session.style("A", null),
            () -> session.cell("S", "A1", BigDecimal.ONE))) {
      thrown.add(assertThrows(IllegalStateException.class, call::run).getMessage());
    }

    String ended =
        "the write session has ended: use it inside build, and check whether build started"
            + " asynchronous work and returned without waiting for it";
    assertEquals(Arrays.asList(ended, ended, ended), thrown);
  }

  @Test
  void writeSessionHasOnlyThePublicMethodsListed() {
    assertEquals(
        Arrays.asList(
            "public <T> void WriteSession.appendRows(java.lang.String,java.lang.Iterable<T>)",
            "public <T> void WriteSession.appendRows(java.lang.String,java.lang.Iterable<T>,"
                + "java.lang.Iterable<? extends java.util.Map<java.lang.String, ?>>)",
            "public <T> void WriteSession.replaceRows(java.lang.String,java.lang.Iterable<T>)",
            "public <T> void WriteSession.replaceRows(java.lang.String,java.lang.Iterable<T>,"
                + "java.lang.Iterable<? extends java.util.Map<java.lang.String, ?>>)",
            "public <T> void WriteSession.rows(java.lang.String,java.lang.Iterable<T>)",
            "public <T> void WriteSession.rows(java.lang.String,java.lang.Iterable<T>,"
                + "java.lang.Iterable<? extends java.util.Map<java.lang.String, ?>>)",
            "public boolean WriteSession.stopped()",
            "public void WriteSession.activateSheet(java.lang.String)",
            "public void WriteSession.addSheet(java.lang.String)",
            "public void WriteSession.addSheet(java.lang.String,java.lang.Integer)",
            "public void WriteSession.addTable(java.lang.String,java.lang.String,java.lang.String,"
                + "java.lang.Iterable<java.lang.String>)",
            "public void WriteSession.addTable(java.lang.String,java.lang.String,java.lang.String,"
                + "java.lang.Iterable<java.lang.String>,TableOptions)",
            "public void WriteSession.appendRows(java.lang.String,java.util.stream.Stream<?>)",
            "public void WriteSession.appendRows(java.lang.String,java.util.stream.Stream<?>,"
                + "java.lang.Iterable<? extends java.util.Map<java.lang.String, ?>>)",
            "public void WriteSession.autoFilter(java.lang.String,java.lang.String)",
            "public void WriteSession.cell(java.lang.String,java.lang.String,java.lang.Object)",
            "public void WriteSession.cell(java.lang.String,java.lang.String,java.lang.Object,"
                + "java.lang.String)",
            "public void WriteSession.cell(java.lang.String,java.lang.String,java.lang.Object,"
                + "java.lang.String,java.lang.Boolean)",
            "public void WriteSession.columnWidth(java.lang.String,java.lang.String,"
                + "java.lang.Number)",
            "public void WriteSession.deleteSheet(java.lang.String)",
            "public void WriteSession.freezePanes(java.lang.String,java.lang.Integer,"
                + "java.lang.Integer)",
            "public void WriteSession.hyperlink(java.lang.String,java.lang.String,HyperlinkOptions)",
            "public void WriteSession.merge(java.lang.String,java.lang.String)",
            "public void WriteSession.merge(java.lang.String,java.lang.String,java.lang.Boolean)",
            "public void WriteSession.moveSheet(java.lang.String,int)",
            "public void WriteSession.note(java.lang.String,java.lang.String,java.lang.String)",
            "public void WriteSession.note(java.lang.String,java.lang.String,java.lang.String,"
                + "java.lang.String)",
            "public void WriteSession.protectSheet(java.lang.String)",
            "public void WriteSession.protectSheet(java.lang.String,ProtectOptions)",
            "public void WriteSession.rawOp(java.util.Map<java.lang.String, ?>)",
            "public void WriteSession.removeDefinedName(java.lang.String)",
            "public void WriteSession.removeDefinedName(java.lang.String,java.lang.String)",
            "public void WriteSession.renameSheet(java.lang.String,java.lang.String)",
            "public void WriteSession.replaceRows(java.lang.String,java.util.stream.Stream<?>)",
            "public void WriteSession.replaceRows(java.lang.String,java.util.stream.Stream<?>,"
                + "java.lang.Iterable<? extends java.util.Map<java.lang.String, ?>>)",
            "public void WriteSession.rowHeight(java.lang.String,int,java.lang.Number)",
            "public void WriteSession.rows(java.lang.String,java.util.stream.Stream<?>)",
            "public void WriteSession.rows(java.lang.String,java.util.stream.Stream<?>,"
                + "java.lang.Iterable<? extends java.util.Map<java.lang.String, ?>>)",
            "public void WriteSession.setDefinedName(java.lang.String,java.lang.String)",
            "public void WriteSession.setDefinedName(java.lang.String,java.lang.String,"
                + "java.lang.String)",
            "public void WriteSession.setSheetState(java.lang.String,java.lang.String)",
            "public void WriteSession.style(java.lang.String,StyleFormat)",
            "public void WriteSession.styleCell(java.lang.String,java.lang.String,java.lang.String)",
            "public void WriteSession.styleCell(java.lang.String,java.lang.String,java.lang.String,"
                + "java.lang.Boolean)",
            "public void WriteSession.unmerge(java.lang.String,java.lang.String)",
            "public void WriteSession.unprotectSheet(java.lang.String)"),
        WriteOutputs.publicMethods(WriteSession.class));
  }

  private static byte[] merged() throws IOException {
    return Files.readAllBytes(Repo.ROOT.resolve("fixtures/merged.xlsx"));
  }
}
