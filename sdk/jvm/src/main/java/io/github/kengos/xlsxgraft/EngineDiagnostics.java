// Reads the JSON xlsx_graft_book_diagnostics writes,
// {"has_errors": B, "error": E, "diagnostics": [...]}. Its readers of diagnostics and of the
// members of a JSON object also read the results that VerifyReport, ViewReport, ViewContent and
// WriteReport get.

package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;

final class EngineDiagnostics {

  /** What a book whose diagnostics could not be read reports: nothing but the package's failure. */
  static final Report UNREAD = new Report(false, null, Collections.<Diagnostic>emptyList());

  private EngineDiagnostics() {}

  /**
   * The report {@code json} holds.
   *
   * @throws Json.UnreadableException the bytes are not JSON of that shape
   */
  static Report call(byte[] json) throws Json.UnreadableException {
    Map<String, Object> report = object(Json.parse(json), "the diagnostics");
    Object error = member(report, "error");
    List<Diagnostic> diagnostics = diagnostics(report);
    Map<String, Object> failure = error == null ? null : object(error, "error");
    return new Report(
        of(Boolean.class, member(report, "has_errors"), "has_errors"),
        failure == null
            ? null
            : StatusDiagnostic.error(text(failure, "code"), text(failure, "message")),
        diagnostics);
  }

  /**
   * The diagnostics of the result {@code report}, which VerifyReport, ViewReport and WriteReport
   * read too.
   */
  static List<Diagnostic> diagnostics(Map<String, Object> report) throws Json.UnreadableException {
    return diagnostics(report, "diagnostics");
  }

  /** The diagnostics in the array that the member {@code name} of {@code report} holds. */
  static List<Diagnostic> diagnostics(Map<String, Object> report, String name)
      throws Json.UnreadableException {
    List<Diagnostic> diagnostics = new ArrayList<>();
    for (Object record : list(report, name)) {
      diagnostics.add(diagnostic(object(record, "a diagnostic")));
    }
    return diagnostics;
  }

  /** The diagnostic the JSON object {@code record} holds. */
  static Diagnostic diagnostic(Map<String, Object> record) throws Json.UnreadableException {
    Object decidedBy = member(record, "decidedBy");
    return new Diagnostic(
        text(record, "code"),
        text(record, "severity"),
        text(record, "message"),
        object(member(record, "args"), "args"),
        object(member(record, "location"), "location"),
        decidedBy == null ? null : object(decidedBy, "decidedBy"),
        member(record, "fix"));
  }

  /** The result's {@code error} (io) that {@code error} holds, or null when it has none. */
  static Diagnostic failure(Object error) throws Json.UnreadableException {
    if (error == null) {
      return null;
    }
    Map<String, Object> failure = object(error, "error");
    return StatusDiagnostic.error(text(failure, "code"), text(failure, "message"));
  }

  // A member that is there, null or not.
  static Object member(Map<String, Object> record, String name) throws Json.UnreadableException {
    if (!record.containsKey(name)) {
      throw new Json.UnreadableException("no `" + name + "`");
    }
    return record.get(name);
  }

  static String text(Map<String, Object> record, String name) throws Json.UnreadableException {
    return of(String.class, member(record, name), name);
  }

  // A member that is an array.
  static List<?> list(Map<String, Object> record, String name) throws Json.UnreadableException {
    return of(List.class, member(record, name), name);
  }

  // A member that is true or false.
  static boolean flag(Map<String, Object> record, String name) throws Json.UnreadableException {
    return of(Boolean.class, member(record, name), name);
  }

  // A member that is a string or null.
  static String nullableText(Map<String, Object> record, String name)
      throws Json.UnreadableException {
    Object value = member(record, name);
    return value == null ? null : of(String.class, value, name);
  }

  // A member that is a whole number that an int holds.
  static int integer(Map<String, Object> record, String name) throws Json.UnreadableException {
    long number = of(Long.class, member(record, name), name);
    if (number < Integer.MIN_VALUE || number > Integer.MAX_VALUE) {
      throw new Json.UnreadableException("`" + name + "` is " + number + ", beyond an int");
    }
    return (int) number;
  }

  @SuppressWarnings("unchecked") // Json reads every object as a Map<String, Object>.
  static Map<String, Object> object(Object value, String name) throws Json.UnreadableException {
    return (Map<String, Object>) of(Map.class, value, name);
  }

  static <T> T of(Class<T> type, Object value, String name) throws Json.UnreadableException {
    if (!type.isInstance(value)) {
      throw new Json.UnreadableException(
          "`"
              + name
              + "` is "
              + (value == null ? "null" : "a " + value.getClass().getSimpleName())
              + ", not a "
              + type.getSimpleName());
    }
    return type.cast(value);
  }

  /** What the book said. */
  static final class Report {

    /** Whether a diagnostic is an error. */
    final boolean hasErrors;

    /** Its first failure, or null. */
    final Diagnostic error;

    final List<Diagnostic> diagnostics;

    Report(boolean hasErrors, Diagnostic error, List<Diagnostic> diagnostics) {
      this.hasErrors = hasErrors;
      this.error = error;
      this.diagnostics = diagnostics;
    }
  }
}
