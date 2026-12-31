// The detail of a diagnostic: the whole of a message that quotes a text short, the engine's
// `error.detail` and what the package writes of its own (docs/sdk.md § The `detail` of an error).

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.QuotedTest.times;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.jna.ptr.PointerByReference;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class DiagnosticDetailTest {

  private static final String REASON = "No such file or directory (os error 2)";

  @TempDir Path dir;

  // A path of `length` characters in a directory there is not.
  private static String missing(int length) {
    return "/nowhere/" + times("x", length - 9);
  }

  // The engine's Echo of `path`.
  private static String echoed(String path) {
    String line = path.replace("\n", "");
    return line.length() > 200 ? line.substring(0, 200) + "\u2026" : line;
  }

  // The `io` errors of an open: the C ABI's, and a result's of verify, tree, describeSheet and a
  // write session.
  private List<Diagnostic> openErrors(String path) {
    Book book = XlsxReader.open(Paths.get(path));
    book.close();
    return Arrays.asList(
        book.result().error(),
        new Verifier().verify(Paths.get(path)).error(),
        new Viewer().tree(Paths.get(path)).error(),
        new Viewer().describeSheet(Paths.get(path)).error(),
        new Writer().open(Paths.get(path), dir.resolve("out.xlsx"), session -> {}).error());
  }

  private static List<String> openSentences(String path) {
    String opened = path + " could not be opened: " + REASON;
    return Arrays.asList(path + ": " + REASON, opened, opened, opened, opened);
  }

  private static List<String> messages(List<Diagnostic> errors) {
    List<String> messages = new ArrayList<>();
    errors.forEach(error -> messages.add(error.message()));
    return messages;
  }

  private static List<String> details(List<Diagnostic> errors) {
    List<String> details = new ArrayList<>();
    errors.forEach(error -> details.add(error.detail()));
    return details;
  }

  @Test
  void thereIsNoDetailForAPathTheMessageHoldsWhole() {
    for (String path : Arrays.asList(missing(20), missing(200))) {
      List<Diagnostic> errors = openErrors(path);

      assertEquals(openSentences(path), messages(errors));
      assertEquals(Arrays.asList(null, null, null, null, null), details(errors));
    }
  }

  @Test
  void theDetailIsTheWholeSentenceForAPathTheMessageCutsOrTakesALineFeedFrom() {
    for (String path : Arrays.asList(missing(201), "/nowhere/a\nb")) {
      List<Diagnostic> errors = openErrors(path);

      assertEquals(openSentences(echoed(path)), messages(errors));
      assertEquals(openSentences(path), details(errors));
    }
  }

  @Test
  void anOutputInADirectoryThereIsNotHasTheWholeSentenceInTheDetail() {
    Path output = Paths.get(missing(201), "out.xlsx");

    Diagnostic error = new Writer().create(output, session -> session.addSheet("A")).error();

    // The engine quotes the system's sentence, cut as a whole. Its path is that of a temporary file
    // beside the output, the name of which is random.
    String sentence = REASON + " at path \"" + missing(201) + "/.xlsx-graft-";
    assertEquals("writing the zip failed: " + echoed(sentence), error.message());
    assertTrue(error.detail().startsWith("writing the zip failed: " + sentence), error.detail());
  }

  @Test
  void theDetailOfAFailureIsNotKeptForTheNext() {
    XlsxReader.open(Paths.get(missing(201))).close();
    Book book = XlsxReader.open(Paths.get(missing(20)));
    book.close();

    assertNull(book.result().error().detail());
  }

  @Test
  void theDetailIsTheWholeSentenceForALongNameOfASheetThereIsNot() {
    byte[] data = Workbook.xlsx(Workbook.worksheet("Data", ""));
    String name = times("n", 201);

    Book book = XlsxReader.openBytes(data);
    try (Book open = book) {
      open.sheet(name).rows();
    }
    Diagnostic read = book.result().error();
    Diagnostic view =
        new Viewer().describeSheetBytes(data, SheetRequest.first().sheet(name)).error();

    for (Diagnostic error : Arrays.asList(read, view)) {
      assertEquals("no sheet is named \"" + times("n", 200) + "\u2026\"", error.message());
      assertEquals("no sheet is named \"" + name + "\"", error.detail());
    }
  }

  @Test
  void aFileThePackageReadsItselfHasTheWholeErrorInTheDetail() {
    String sentence = "the file could not be read: ";
    // The exception's message is the path alone, so its name is quoted with it.
    String missingFile = "java.nio.file.NoSuchFileException: ";
    int room = 200 - missingFile.length();
    for (String path : Arrays.asList(missing(room), missing(room + 1), "/nowhere/a\nb")) {
      Diagnostic error = new Verifier().verify(NonUnicodePath.standingFor(Paths.get(path))).error();

      boolean whole = path.equals(missing(room));
      String shown =
          path.equals(missing(room + 1)) ? missing(room) + "..." : path.replace("\n", " ");
      assertEquals(sentence + missingFile + shown, error.message());
      assertEquals(whole ? null : sentence + missingFile + path, error.detail());
    }
  }

  @Test
  void theEnginesDetailIsCopiedFromEveryResult() throws Json.UnreadableException {
    String error = "{\"code\":\"io\",\"message\":\"m\",\"detail\":\"whole\"}";
    String result = "{\"ok\":false,\"error\":" + error + ",\"diagnostics\":[]}";
    String book = "{\"has_errors\":true,\"error\":" + error + ",\"diagnostics\":[]}";

    assertEquals(
        "whole", VerifyReport.call(0, result.getBytes(StandardCharsets.UTF_8)).error().detail());
    assertEquals(
        "whole", EngineDiagnostics.call(book.getBytes(StandardCharsets.UTF_8)).error.detail());
  }

  @Test
  void theDetailIsTheWholeSentenceOfAFailureToStartAWriteSession() {
    // The session's handle is not made, and the thread's last failure is that of the open here.
    WriteSpy spy = new WriteSpy();
    spy.statuses.put("bytes", StatusDiagnostic.IO);
    spy.before.put("bytes", () -> XlsxReader.open(Paths.get(missing(201))).close());

    Diagnostic error = spy.writer().createBytes(session -> {}).error();

    assertEquals(echoed(missing(201)) + ": " + REASON, error.message());
    assertEquals(missing(201) + ": " + REASON, error.detail());
  }

  @Test
  void aCapiLendsNoDetailAfterAFailureWhoseMessageIsWhole() {
    Capi capi = new Capi(Library.open(Repo.ENGINE_LIBRARY, Collections.<String, String>emptyMap()));
    List<String> details = new ArrayList<>();

    for (String path : Arrays.asList(missing(201), missing(20))) {
      capi.bookOpenPath(Capi.utf8(path), new PointerByReference());
      details.add(capi.reasonDetail());
    }

    assertEquals(Arrays.asList(missing(201) + ": " + REASON, null), details);
  }

  @Test
  void aSurrogateOnItsOwnIsUfffdInTheDetail() {
    Diagnostic error = StatusDiagnostic.quoting("io", "a\ud800b\udc00", text -> "(" + text + ")");

    assertEquals("(a b )", error.message());
    assertEquals("(a\ufffdb\ufffd)", error.detail());
  }

  @Test
  void overAnyTextTheMessageIsOneLineAndThereIsADetailExactlyWhenItIsNotTheWhole() {
    String[] alphabet = {"a", " ", "\u00e9", "\ud83d\ude00", "\n", "\u2028", "\u200d", "\u001b"};
    String lone = "\ud800";
    Random random = new Random(428);
    for (int i = 0; i < 1000; i++) {
      StringBuilder text = new StringBuilder();
      int length = 190 + random.nextInt(21);
      boolean plain = random.nextBoolean();
      for (int at = 0; at < length; at++) {
        int pick = plain ? 0 : random.nextInt(alphabet.length + 1);
        text.append(pick == alphabet.length ? lone : alphabet[pick]);
      }

      Diagnostic made = StatusDiagnostic.quoting("io", text.toString(), shown -> "(" + shown + ")");
      String whole = "(" + text.toString().replace(lone, "\ufffd") + ")";

      assertTrue(
          made.message().codePoints().noneMatch(p -> p == '\n' || p == 0x2028), made.message());
      assertEquals(made.message().equals(whole) ? null : whole, made.detail());
    }
  }

  @Test
  void aTextTheEngineWroteIsQuotedWithNoDetail() {
    String reason = "a\n" + times("x", 300);

    Diagnostic error = ReportErrors.unreadable(new Json.UnreadableException(reason));

    assertEquals(
        "the engine's result could not be read: a " + times("x", 198) + "...", error.message());
    assertNull(error.detail());
  }
}
