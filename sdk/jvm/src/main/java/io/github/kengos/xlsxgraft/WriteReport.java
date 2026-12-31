// Turns what a write session returned into a Result: the status of its finish, the keys "ok",
// "error", "diagnostics", "sheets", "stylesPart" and "carriedDiagnostics" of the result's JSON, and
// the workbook. Stop is not a key of the JSON: it is computed from the line of the first error
// diagnostic. One of these keys missing ("error" is read only when "ok" is false), a value of the
// wrong type or a number that does not fit an int makes a diagnostics_unreadable failure.

package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

final class WriteReport {

  // A pointer to an element of "rows" or to a value inside one. At most 9 digits, so the number
  // fits an int.
  private static final Pattern ROW = Pattern.compile("/rows/([0-9]{1,9})(?:/.*)?", Pattern.DOTALL);

  private WriteReport() {}

  /**
   * The result of a session whose handle was not made: {@code io} with the engine's {@code message}
   * and {@code detail}, or as {@link #call} for another status. It has no value.
   *
   * @throws XlsxGraftException as {@link #call}
   */
  static Result<WriteOutput> notStarted(int status, String message, String detail) {
    if (status == StatusDiagnostic.IO) {
      return Result.failure(
          Collections.<Diagnostic>emptyList(), StatusDiagnostic.of(status, message, detail));
    }
    return call(
        new WriteHandle.Finished(
            status,
            null,
            null,
            0,
            Collections.<Integer>emptyList(),
            Collections.<Integer>emptyList()));
  }

  /**
   * The result of the session whose finish returned {@code finished}. It is a success when the
   * engine's {@code ok} is true. A failure has a value too; the value is null only when there is no
   * result JSON that can be read.
   *
   * @throws XlsxGraftException the status is {@code XLSX_GRAFT_ERR_INVALID_ARG}, which only a call
   *     this package built wrongly gets
   */
  static Result<WriteOutput> call(WriteHandle.Finished finished) {
    if (finished.status == StatusDiagnostic.OK) {
      return parsed(finished);
    }
    if (finished.status == StatusDiagnostic.INVALID_ARG) {
      throw ReportErrors.bug(finished.status);
    }
    return Result.failure(
        Collections.<Diagnostic>emptyList(), StatusDiagnostic.of(finished.status));
  }

  private static Result<WriteOutput> parsed(WriteHandle.Finished finished) {
    try {
      Map<String, Object> report =
          EngineDiagnostics.object(Json.parse(finished.json), "the result");
      List<Diagnostic> diagnostics = EngineDiagnostics.diagnostics(report);
      boolean ok = EngineDiagnostics.flag(report, "ok");
      WriteOutput output =
          new WriteOutput(
              ok ? finished.workbook : null,
              sheets(report),
              stylesPart(report),
              EngineDiagnostics.diagnostics(report, "carriedDiagnostics"),
              stop(diagnostics, finished));
      return ok
          ? Result.ok(output, diagnostics)
          : Result.failure(
              diagnostics,
              EngineDiagnostics.failure(EngineDiagnostics.member(report, "error")),
              output);
    } catch (Json.UnreadableException unreadable) {
      return Result.failure(
          Collections.<Diagnostic>emptyList(), ReportErrors.unreadable(unreadable));
    }
  }

  private static List<WriteOutputSheet> sheets(Map<String, Object> report)
      throws Json.UnreadableException {
    List<WriteOutputSheet> sheets = new ArrayList<>();
    for (Object element : EngineDiagnostics.list(report, "sheets")) {
      Map<String, Object> sheet = EngineDiagnostics.object(element, "a sheet");
      sheets.add(
          new WriteOutputSheet(
              EngineDiagnostics.text(sheet, "name"),
              EngineDiagnostics.flag(sheet, "added"),
              number(sheet, "firstRow"),
              number(sheet, "lastRow"),
              EngineDiagnostics.nullableText(sheet, "rowsOp")));
    }
    return sheets;
  }

  private static Integer number(Map<String, Object> record, String name)
      throws Json.UnreadableException {
    return EngineDiagnostics.member(record, name) == null
        ? null
        : EngineDiagnostics.integer(record, name);
  }

  private static WriteOutputStylesPart stylesPart(Map<String, Object> report)
      throws Json.UnreadableException {
    Object member = EngineDiagnostics.member(report, "stylesPart");
    if (member == null) {
      return null;
    }
    Map<String, Object> styles = EngineDiagnostics.object(member, "stylesPart");
    return new WriteOutputStylesPart(
        EngineDiagnostics.integer(styles, "cellFormats"),
        EngineDiagnostics.integer(styles, "cellFormatsAdded"));
  }

  // The call that wrote the line of the first error diagnostic. Null when there is no error
  // diagnostic, when it has no line, and when the line is not one that a call wrote in the chunk
  // the engine ended the session in.
  private static WriteOutputStop stop(List<Diagnostic> diagnostics, WriteHandle.Finished finished)
      throws Json.UnreadableException {
    for (Diagnostic diagnostic : diagnostics) {
      if ("error".equals(diagnostic.severity())) {
        if (!diagnostic.location().containsKey("line")) {
          return null;
        }
        int line = EngineDiagnostics.integer(diagnostic.location(), "line");
        Integer call = finished.callAt(line);
        return call == null
            ? null
            : new WriteOutputStop(
                call, item(diagnostic.location().get("pointer"), finished.firstItemAt(line)));
      }
    }
    return null;
  }

  // Which element of the rows given to a row method `pointer` points to, in a line that starts at
  // the element `firstItem`. Null when no row method wrote the line, and when the pointer is
  // neither /rows/N nor a pointer under it.
  private static Integer item(Object pointer, Integer firstItem) {
    if (firstItem == null || !(pointer instanceof String)) {
      return null;
    }
    Matcher row = ROW.matcher((String) pointer);
    return row.matches() ? firstItem + Integer.parseInt(row.group(1)) : null;
  }
}
