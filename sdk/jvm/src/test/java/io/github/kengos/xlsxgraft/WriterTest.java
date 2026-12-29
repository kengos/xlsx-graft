// Writer from its public entry points, over the real engine. WriteSpy records the NDJSON sent and
// the calls on the handle; a test that needs no record uses a Writer made as a user makes one.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriteOutputs.assertOutput;
import static io.github.kengos.xlsxgraft.WriteOutputs.sheet;
import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.time.Instant;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicReference;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class WriterTest {

  private static final String ADD_SHEET = "{\"op\":\"addSheet\",\"name\":\"Sheet1\"}\n";
  private static final String ENDED =
      "the write session has ended: use it inside build, and check whether build started"
          + " asynchronous work and returned without waiting for it";

  @TempDir Path dir;

  private final WriteSpy spy = new WriteSpy();

  @Test
  void createSendsTheOpsAndSavesAWorkbookThatReadsBack() {
    Path output = dir.resolve("out.xlsx");

    Result<WriteOutput> result =
        spy.writer()
            .create(
                output,
                session -> {
                  session.rawOp(addSheet("Sheet1"));
                  session.rawOp(
                      map(
                          "op",
                          "rows",
                          "sheet",
                          "Sheet1",
                          "rows",
                          Arrays.asList(map("cells", Arrays.asList("a", 1)))));
                });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}\n"
                + ADD_SHEET
                + "{\"op\":\"rows\",\"sheet\":\"Sheet1\",\"rows\":[{\"cells\":[\"a\",1]}]}\n"
                + "{\"op\":\"save\"}\n"),
        spy.chunks);
    assertSaved(result, Arrays.asList(sheet("Sheet1", true, 1, 1, null)));
    assertEquals(Arrays.asList("path", "send", "finish", "result", "workbook", "close"), spy.calls);
    assertEquals(Arrays.asList(new Row(1, Arrays.<Object>asList("a", 1.0))), rows(output));
  }

  @Test
  void anOpThatIsNotValidStopsTheSessionSoLaterOpsAreNotSentAndNoFileIsWritten() {
    Path output = dir.resolve("out.xlsx");
    List<Boolean> stopped = new ArrayList<>();

    Result<WriteOutput> result =
        spy.writer()
            .create(
                output,
                session -> {
                  stopped.add(session.stopped());
                  session.rawOp(map("op", "addSheet"));
                  stopped.add(session.stopped());
                  session.rawOp(addSheet("Sheet1"));
                });

    assertEquals(Arrays.asList(false, true), stopped);
    assertFalse(result.success());
    assertTrue(result.failed());
    assertNull(result.error());
    assertEquals(1, result.diagnostics().size());
    assertDiagnostic(
        result.diagnostics().get(0),
        "op_invalid",
        "error",
        "the op has no `name`",
        map("reason", "required", "op", "addSheet", "hint", "name"),
        map("line", 2L, "pointer", ""),
        null,
        null);
    assertOutput(
        result.value(),
        null,
        Collections.<List<Object>>emptyList(),
        null,
        Collections.<Diagnostic>emptyList(),
        Arrays.<Object>asList(0, null));
    assertFalse(Files.exists(output));
    assertEquals(Arrays.asList("{\"op\":\"create\"}\n", "{\"op\":\"addSheet\"}\n"), spy.chunks);
  }

  @Test
  void createBytesReturnsTheWorkbook() {
    Result<WriteOutput> result =
        spy.writer()
            .createBytes(
                session -> {
                  session.rawOp(addSheet("Sheet1"));
                });

    assertSavedInMemory(result, Arrays.asList(added("Sheet1")));
    byte[] workbook = result.value().workbook();
    assertEquals(Collections.singletonList("Sheet1"), sheetNames(workbook));
    assertEquals("bytes", spy.calls.get(0));
  }

  @Test
  void openAndOpenBytesAddToTheWorkbookGiven() throws IOException {
    Path input = dir.resolve("in.xlsx");
    Path output = dir.resolve("out.xlsx");
    spy.writer().create(input, session -> session.rawOp(addSheet("Sheet1")));

    Result<WriteOutput> file =
        spy.writer().open(input, output, session -> session.rawOp(addSheet("Data")));
    Result<WriteOutput> bytes =
        spy.writer()
            .openBytes(Files.readAllBytes(input), session -> session.rawOp(addSheet("Data")));

    assertSaved(file, Arrays.asList(had("Sheet1"), added("Data")));
    assertEquals(Arrays.asList("Sheet1", "Data"), sheetNames(Files.readAllBytes(output)));
    assertSavedInMemory(bytes, Arrays.asList(had("Sheet1"), added("Data")));
    assertEquals(Arrays.asList("Sheet1", "Data"), sheetNames(bytes.value().workbook()));
    assertEquals(
        "{\"op\":\"open\"}\n{\"op\":\"addSheet\",\"name\":\"Data\"}\n{\"op\":\"save\"}\n",
        spy.chunks.get(2));
  }

  @Test
  void aBuildThatReturnsFromTheMiddleIsSaved() {
    Path output = dir.resolve("out.xlsx");

    Result<WriteOutput> result =
        spy.writer()
            .create(
                output,
                session -> {
                  session.rawOp(addSheet("Sheet1"));
                  if (!session.stopped()) {
                    return;
                  }
                  session.rawOp(addSheet("Never"));
                });

    assertSaved(result, Arrays.asList(added("Sheet1")));
    assertEquals(
        Arrays.asList("{\"op\":\"create\"}\n" + ADD_SHEET, "{\"op\":\"save\"}\n"), spy.chunks);
    assertTrue(Files.exists(output));
  }

  @Test
  void aSessionWhoseHandleCannotBeMadeFailsWithTheEnginesMessageAndDoesNotCallBuild() {
    spy.statuses.put("path", 3);
    // Leaves the engine's message for this thread, as a write_path that returned IO would.
    spy.before.put("path", WriterTest::openAFileThatIsNotThere);
    List<String> built = new ArrayList<>();

    Result<WriteOutput> result =
        spy.writer().create(dir.resolve("out.xlsx"), session -> built.add("built"));

    assertFalse(result.success());
    assertTrue(result.failed());
    assertNull(result.value());
    assertTrue(result.diagnostics().isEmpty());
    assertDiagnostic(
        result.error(),
        "io",
        "error",
        "/nowhere/book.xlsx: No such file or directory (os error 2)",
        map(),
        map(),
        null,
        null);
    assertTrue(built.isEmpty());
    assertEquals(Arrays.asList("path"), spy.calls);
  }

  @Test
  void anInputThatCannotBeReadIsAnIoErrorAfterBuildIsCalled() {
    List<String> built = new ArrayList<>();

    Result<WriteOutput> result =
        spy.writer()
            .open(
                Paths.get("/nowhere/in.xlsx"),
                dir.resolve("out.xlsx"),
                session -> built.add("built"));

    assertEquals(Arrays.asList("built"), built);
    assertFalse(result.success());
    assertTrue(result.failed());
    assertDiagnostic(
        result.error(),
        "io",
        "error",
        "/nowhere/in.xlsx could not be opened: No such file or directory (os error 2)",
        map(),
        map(),
        null,
        null);
    assertTrue(result.diagnostics().isEmpty());
    assertNoOutput(result.value());
    assertFalse(Files.exists(dir.resolve("out.xlsx")));
  }

  @Test
  void aPolicyTheEngineDoesNotTakeThrowsPolicyInvalid() {
    PolicyInvalidException error =
        assertThrows(
            PolicyInvalidException.class,
            () -> new Writer(map("maxOpsLineBytes", 0), Repo.ENGINE_LIBRARY));

    assertEquals(1, error.diagnostics().size());
    assertDiagnostic(
        error.diagnostics().get(0),
        "policy_invalid",
        "error",
        "the policy `maxOpsLineBytes` is out of range; it must be 1 to 1073741824",
        map("key", "maxOpsLineBytes", "reason", "out_of_range", "hint", "1 to 1073741824"),
        map(),
        null,
        null);
  }

  @Test
  void aPolicyOfMoreThanOneMebibyteOfJsonThrowsPolicyInvalid() {
    Map<String, Object> policy = map("failOn", repeat('a', 1 << 20));

    PolicyInvalidException error =
        assertThrows(PolicyInvalidException.class, () -> new Writer(policy, Repo.ENGINE_LIBRARY));

    assertEquals(1, error.diagnostics().size());
    assertDiagnostic(
        error.diagnostics().get(0),
        "policy_invalid",
        "error",
        "the policy is larger than the 1048576 bytes it may take",
        map("key", "", "reason", "too_large", "hint", "1048576"),
        map(),
        null,
        null);
  }

  @Test
  void rulesThatMakeTheCreateOrOpenLineTooLongFailTheResultWithoutAnException() throws IOException {
    VerifyRules rules = VerifyRules.none().allowFunctions(Arrays.asList(repeat('A', 1 << 20)));
    Path output = dir.resolve("out.xlsx");

    Result<WriteOutput> created =
        spy.writer()
            .create(
                output,
                WriteCreateOptions.none().rules(rules),
                session -> session.rawOp(addSheet("Sheet1")));
    Result<WriteOutput> opened =
        spy.writer()
            .openBytes(
                Files.readAllBytes(Repo.ROOT.resolve("fixtures/table.xlsx")),
                WriteOpenOptions.none().rules(rules),
                session -> session.rawOp(addSheet("Sheet1")));

    for (Result<WriteOutput> result : Arrays.asList(created, opened)) {
      assertFalse(result.success());
      assertTrue(result.failed());
      assertNull(result.error());
      assertEquals(1, result.diagnostics().size());
      assertDiagnostic(
          result.diagnostics().get(0),
          "op_invalid",
          "error",
          "the line is longer than the 1048576 bytes an op may take",
          map("reason", "too_large", "op", "", "hint", "1048576"),
          map("line", 1L),
          null,
          null);
      assertNoOutput(result.value());
    }
    assertFalse(Files.exists(output));
  }

  @Test
  void anExceptionOfBuildIsThrownToTheCallerAsTheSameInstanceAndNothingIsSaved() {
    Path output = dir.resolve("out.xlsx");
    IOException checked = new IOException("source");
    IllegalStateException unchecked = new IllegalStateException("source");
    AssertionError error = new AssertionError("source");

    IOException thrownChecked =
        assertThrows(
            IOException.class,
            () ->
                spy.writer()
                    .<IOException>create(
                        output,
                        session -> {
                          session.rawOp(addSheet("Sheet1"));
                          throw checked;
                        }));
    IllegalStateException thrownUnchecked =
        assertThrows(
            IllegalStateException.class,
            () ->
                spy.writer()
                    .create(
                        output,
                        session -> {
                          throw unchecked;
                        }));
    AssertionError thrownError =
        assertThrows(
            AssertionError.class,
            () ->
                spy.writer()
                    .create(
                        output,
                        session -> {
                          throw error;
                        }));

    assertSame(checked, thrownChecked);
    assertSame(unchecked, thrownUnchecked);
    assertSame(error, thrownError);
    assertFalse(Files.exists(output));
    assertEquals(Arrays.asList("path", "close", "path", "close", "path", "close"), spy.calls);
  }

  @Test
  void anExceptionOfCloseIsSuppressedInTheExceptionOfBuild() {
    IOException checked = new IOException("source");
    IllegalStateException closing = new IllegalStateException("close");
    spy.before.put(
        "close",
        () -> {
          throw closing;
        });

    IOException thrown =
        assertThrows(
            IOException.class,
            () ->
                spy.writer()
                    .<IOException>createBytes(
                        session -> {
                          throw checked;
                        }));

    assertSame(checked, thrown);
    assertArrayEquals(new Throwable[] {closing}, thrown.getSuppressed());
  }

  @Test
  void aNullArgumentThrowsNullPointerAndNoHandleIsMade() {
    Writer writer = spy.writer();
    Path path = dir.resolve("a.xlsx");
    byte[] data = new byte[0];
    WriteBuild<RuntimeException> build = session -> {};
    WriteCreateOptions create = WriteCreateOptions.none();
    WriteOpenOptions open = WriteOpenOptions.none();

    assertNullPointer("output", () -> writer.create(null, build));
    assertNullPointer("output", () -> writer.create(null, create, build));
    assertNullPointer("options", () -> writer.create(path, null, build));
    assertNullPointer("build", () -> writer.create(path, (WriteBuild<RuntimeException>) null));
    assertNullPointer("build", () -> writer.create(path, create, null));
    assertNullPointer("options", () -> writer.createBytes(null, build));
    assertNullPointer("build", () -> writer.createBytes((WriteBuild<RuntimeException>) null));
    assertNullPointer("build", () -> writer.createBytes(create, null));
    assertNullPointer("input", () -> writer.open(null, path, build));
    assertNullPointer("output", () -> writer.open(path, null, build));
    assertNullPointer("options", () -> writer.open(path, path, null, build));
    assertNullPointer("build", () -> writer.open(path, path, (WriteBuild<RuntimeException>) null));
    assertNullPointer("data", () -> writer.openBytes(null, build));
    assertNullPointer("options", () -> writer.openBytes(data, null, build));
    assertNullPointer("build", () -> writer.openBytes(data, (WriteBuild<RuntimeException>) null));
    assertTrue(spy.calls.isEmpty());
  }

  @Test
  void aPathThatIsNotUnicodeThrowsIllegalArgumentAndNoHandleIsMade() {
    Writer writer = spy.writer();
    Path path = dir.resolve("a.xlsx");
    Path bad = NonUnicodePath.standingFor(path);
    WriteBuild<RuntimeException> build = session -> {};

    IllegalArgumentException output =
        assertThrows(IllegalArgumentException.class, () -> writer.create(bad, build));
    IllegalArgumentException input =
        assertThrows(IllegalArgumentException.class, () -> writer.open(bad, path, build));
    IllegalArgumentException openOutput =
        assertThrows(IllegalArgumentException.class, () -> writer.open(path, bad, build));

    assertEquals(
        "`output` holds an unpaired surrogate, so it cannot be encoded as UTF-8, which the engine"
            + " needs",
        output.getMessage());
    assertEquals(
        "`input` holds an unpaired surrogate, so it cannot be encoded as UTF-8, which the engine"
            + " needs",
        input.getMessage());
    assertEquals(output.getMessage(), openOutput.getMessage());
    assertTrue(spy.calls.isEmpty());
  }

  @Test
  void theSessionCannotBeUsedAfterBuildReturned() {
    AtomicReference<WriteSession> kept = new AtomicReference<>();
    spy.writer().createBytes(session -> kept.set(session));

    assertEnded(() -> kept.get().rawOp(addSheet("Sheet1")));
    assertEnded(() -> kept.get().stopped());
  }

  @Test
  void theCreateOptionsMakeTheCreateLineAndTheSaveLineOfCreateAndCreateBytes() {
    WriteCreateOptions options =
        WriteCreateOptions.none()
            .defaultFont("Yu Gothic", 11)
            .defaultRowHeight(20.5)
            .created(Instant.parse("2026-01-02T03:04:05.900Z"))
            .modified(Instant.parse("2026-02-03T04:05:06Z"))
            .rules(
                VerifyRules.none()
                    .targets(Arrays.asList("excel >= 2016"))
                    .allowParts(Arrays.asList("macro")));
    String sent =
        "{\"op\":\"create\",\"default\":{\"font\":{\"name\":\"Yu Gothic\",\"size\":11},"
            + "\"rowHeight\":20.5},\"rules\":{\"targets\":[\"excel >= 2016\"],"
            + "\"parts\":{\"allow\":[\"macro\"]}}}\n"
            + ADD_SHEET
            + "{\"op\":\"save\",\"properties\":{\"created\":\"2026-01-02T03:04:05Z\","
            + "\"modified\":\"2026-02-03T04:05:06Z\"}}\n";

    Result<WriteOutput> file =
        spy.writer()
            .create(dir.resolve("out.xlsx"), options, session -> session.rawOp(addSheet("Sheet1")));
    Result<WriteOutput> bytes =
        spy.writer().createBytes(options, session -> session.rawOp(addSheet("Sheet1")));

    assertSaved(file, Arrays.asList(added("Sheet1")));
    assertSavedInMemory(bytes, Arrays.asList(added("Sheet1")));
    assertEquals(Arrays.asList(sent, sent), spy.chunks);
  }

  @Test
  void theOpenOptionsMakeTheOpenLineAndTheSaveLineOfOpenAndOpenBytes() throws IOException {
    Path input = dir.resolve("in.xlsx");
    spy.writer().create(input, session -> session.rawOp(addSheet("Sheet1")));
    spy.chunks.clear();
    WriteOpenOptions options =
        WriteOpenOptions.none()
            .modified(Instant.parse("2026-02-03T04:05:06Z"))
            .rules(VerifyRules.none().failOn("warn"));
    String sent =
        "{\"op\":\"open\",\"rules\":{\"failOn\":\"warn\"}}\n"
            + "{\"op\":\"save\",\"properties\":{\"modified\":\"2026-02-03T04:05:06Z\"}}\n";

    Result<WriteOutput> file =
        spy.writer().open(input, dir.resolve("out.xlsx"), options, session -> {});
    Result<WriteOutput> bytes =
        spy.writer().openBytes(Files.readAllBytes(input), options, session -> {});

    assertSaved(file, Arrays.asList(had("Sheet1")));
    assertSavedInMemory(bytes, Arrays.asList(had("Sheet1")));
    assertEquals(Arrays.asList(sent, sent), spy.chunks);
  }

  @Test
  void theFirstAndTheLastDateOfTheYears1To9999AreWrittenByTheEngine() throws IOException {
    Instant first = Instant.parse("0001-01-01T00:00:00Z");
    Instant last = Instant.parse("9999-12-31T23:59:59.999999999Z");

    Result<WriteOutput> made =
        spy.writer()
            .createBytes(
                WriteCreateOptions.none().created(first).modified(last),
                session -> session.rawOp(addSheet("Sheet1")));
    assertSavedInMemory(made, Arrays.asList(added("Sheet1")));
    String created = part(made.value().workbook(), "docProps/core.xml");
    Result<WriteOutput> edited =
        spy.writer()
            .openBytes(
                made.value().workbook(), WriteOpenOptions.none().modified(first), session -> {});
    assertSavedInMemory(edited, Arrays.asList(had("Sheet1")));
    String modified = part(edited.value().workbook(), "docProps/core.xml");

    assertTrue(created.contains(">0001-01-01T00:00:00Z</dcterms:created>"), created);
    assertTrue(created.contains(">9999-12-31T23:59:59Z</dcterms:modified>"), created);
    assertTrue(modified.contains(">0001-01-01T00:00:00Z</dcterms:modified>"), modified);
  }

  @Test
  void aDateOfTheYear0ThrowsIllegalArgumentToTheCallerOfTheWriterAndNoHandleIsMade() {
    Path output = dir.resolve("out.xlsx");
    Instant yearZero = Instant.parse("0001-01-01T00:00:00Z").minusNanos(1);
    List<Boolean> built = new ArrayList<>();
    WriteBuild<RuntimeException> build = session -> built.add(true);
    Writer writer = spy.writer();

    assertThrows(
        IllegalArgumentException.class,
        () -> writer.create(output, WriteCreateOptions.none().created(yearZero), build));
    assertThrows(
        IllegalArgumentException.class,
        () -> writer.createBytes(WriteCreateOptions.none().modified(yearZero), build));
    assertThrows(
        IllegalArgumentException.class,
        () -> writer.open(output, output, WriteOpenOptions.none().modified(yearZero), build));
    assertThrows(
        IllegalArgumentException.class,
        () -> writer.openBytes(new byte[0], WriteOpenOptions.none().modified(yearZero), build));
    assertEquals(Collections.emptyList(), built);
    assertEquals(Collections.emptyList(), spy.calls);
    assertFalse(Files.exists(output));
  }

  @Test
  void rawOpSendsTheKeysUnchangedAndTextAsUtf8AndLargeNumbersAsJsonNumbers() {
    spy.writer()
        .createBytes(
            session -> {
              session.rawOp(
                  map(
                      "snake_case",
                      "\u65e5\u672c\n",
                      "big",
                      new BigDecimal("1234567890.123456789"),
                      "long",
                      new BigInteger("99999999999999999999")));
              session.rawOp(null);
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}\n"
                + "{\"snake_case\":\"\u65e5\u672c\\u000a\",\"big\":1234567890.123456789,"
                + "\"long\":99999999999999999999}\n"
                + "null\n"
                + "{\"op\":\"save\"}\n"),
        spy.chunks);
  }

  @Test
  void rawOpThrowsIllegalArgumentForWhatJsonCannotWrite() {
    spy.writer()
        .createBytes(
            session -> {
              assertThrows(
                  IllegalArgumentException.class, () -> session.rawOp(map("n", Double.NaN)));
              assertThrows(
                  IllegalArgumentException.class,
                  () -> session.rawOp(map("d", LocalDate.of(2026, 1, 1))));
              assertThrows(IllegalArgumentException.class, () -> session.rawOp(map("s", "\ud800")));
            });

    assertEquals(Arrays.asList("{\"op\":\"create\"}\n{\"op\":\"save\"}\n"), spy.chunks);
  }

  @Test
  void aBuildWithoutACheckedExceptionNeedsNoThrowsClause() {
    Writer writer = new Writer(null, Repo.ENGINE_LIBRARY);

    Result<WriteOutput> result = writer.createBytes(session -> session.rawOp(addSheet("Sheet1")));

    assertSavedInMemory(result, Arrays.asList(added("Sheet1")));
  }

  @Test
  void theConstructorsWithFewerArgumentsFindTheLibraryTheEnvironmentNames() {
    // The gate sets XLSX_GRAFT_LIBRARY, which the package uses before the `library` argument.
    assertSavedInMemory(
        new Writer().createBytes(session -> session.rawOp(addSheet("Sheet1"))),
        Arrays.asList(added("Sheet1")));
    assertSavedInMemory(
        new Writer(null).createBytes(session -> session.rawOp(addSheet("Sheet1"))),
        Arrays.asList(added("Sheet1")));
  }

  private static void openAFileThatIsNotThere() {
    byte[] path = "/nowhere/book.xlsx".getBytes(StandardCharsets.UTF_8);
    WriteSpy.LIBRARY
        .api()
        .xlsx_graft_book_open_path(
            path, new SizeT(path.length), new com.sun.jna.ptr.PointerByReference());
  }

  private static String part(byte[] workbook, String name) throws IOException {
    try (ZipInputStream zip = new ZipInputStream(new ByteArrayInputStream(workbook))) {
      for (ZipEntry entry = zip.getNextEntry(); entry != null; entry = zip.getNextEntry()) {
        if (entry.getName().equals(name)) {
          ByteArrayOutputStream text = new ByteArrayOutputStream();
          byte[] buffer = new byte[1024];
          for (int length = zip.read(buffer); length >= 0; length = zip.read(buffer)) {
            text.write(buffer, 0, length);
          }
          return new String(text.toByteArray(), StandardCharsets.UTF_8);
        }
      }
    }
    throw new AssertionError("no part " + name);
  }

  // A success of a session over a file: every part of the Result and every accessor of its value.
  private static void assertSaved(Result<WriteOutput> result, List<List<Object>> sheets) {
    assertSuccess(result, null, sheets);
  }

  // As assertSaved, for a session in memory, whose value holds the workbook.
  private static void assertSavedInMemory(Result<WriteOutput> result, List<List<Object>> sheets) {
    assertSuccess(result, "PK", sheets);
  }

  private static void assertSuccess(
      Result<WriteOutput> result, String workbook, List<List<Object>> sheets) {
    assertEquals(Collections.<Diagnostic>emptyList(), result.diagnostics());
    assertNull(result.error());
    assertTrue(result.success());
    assertFalse(result.failed());
    assertOutput(
        result.value(),
        workbook,
        sheets,
        Arrays.<Object>asList(1, 0),
        Collections.<Diagnostic>emptyList(),
        null);
  }

  // A sheet the session added, with no row written.
  private static List<Object> added(String name) {
    return sheet(name, true, null, null, null);
  }

  // A sheet the workbook had, with no row written and named by no row op.
  private static List<Object> had(String name) {
    return sheet(name, false, null, null, null);
  }

  private static void assertNoOutput(WriteOutput value) {
    assertOutput(
        value,
        null,
        Collections.<List<Object>>emptyList(),
        null,
        Collections.<Diagnostic>emptyList(),
        null);
  }

  private static void assertDiagnostic(
      Diagnostic diagnostic,
      String code,
      String severity,
      String message,
      Map<String, Object> args,
      Map<String, Object> location,
      Map<String, Object> decidedBy,
      Object fix) {
    assertEquals(
        Arrays.asList(code, severity, message, args, location, decidedBy, fix),
        Arrays.asList(
            diagnostic.code(),
            diagnostic.severity(),
            diagnostic.message(),
            diagnostic.args(),
            diagnostic.location(),
            diagnostic.decidedBy(),
            diagnostic.fix()));
  }

  private static void assertNullPointer(
      String argument, org.junit.jupiter.api.function.Executable call) {
    assertEquals(argument, assertThrows(NullPointerException.class, call).getMessage());
  }

  private static void assertEnded(org.junit.jupiter.api.function.Executable call) {
    assertEquals(ENDED, assertThrows(IllegalStateException.class, call).getMessage());
  }

  private static Map<String, Object> addSheet(String name) {
    return map("op", "addSheet", "name", name);
  }

  static Map<String, Object> map(Object... entries) {
    Map<String, Object> map = new LinkedHashMap<>();
    for (int at = 0; at < entries.length; at += 2) {
      map.put((String) entries[at], entries[at + 1]);
    }
    return map;
  }

  private static String repeat(char c, int times) {
    char[] chars = new char[times];
    Arrays.fill(chars, c);
    return new String(chars);
  }

  private static List<Row> rows(Path workbook) {
    List<Row> rows = new ArrayList<>();
    try (Book book = XlsxReader.open(workbook, Repo.ENGINE_LIBRARY)) {
      for (Row row : book.sheet("Sheet1").rows()) {
        rows.add(row);
      }
    }
    return rows;
  }

  private static List<String> sheetNames(byte[] workbook) {
    List<String> names = new ArrayList<>();
    try (Book book = XlsxReader.openBytes(workbook, Repo.ENGINE_LIBRARY)) {
      for (SheetInfo sheet : book.sheets()) {
        names.add(sheet.name());
      }
    }
    return names;
  }
}
