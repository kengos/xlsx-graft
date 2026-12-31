// Turns a C ABI status other than XLSX_GRAFT_OK into a Diagnostic, for a
// status the engine keeps no failure of: one with no book to keep it (an
// open), or after which its diagnostics cannot be read (a panic).
//
// The statuses that refuse a sheet are named as `xlsx-graft read` names them
// in its end line's `error.code`; the book's diagnostics say them in full,
// naming the sheet. The others name the status codes of
// engine/capi/include/xlsx_graft.h.
//
// Also the package's own "error" diagnostics (error), and the one whose message
// quotes a text short and whose detail has the whole of it (quoting).

package io.github.kengos.xlsxgraft;

import java.util.function.UnaryOperator;

final class StatusDiagnostic {

  static final int OK = 0;
  static final int PANIC = 2;
  static final int IO = 3;
  static final int INVALID_ARG = 4;

  // The status of a view's options that the engine refuses, a fault of the caller's values. It has
  // no row in CODES: a caller gets an exception for it, never a diagnostic.
  static final int REQUEST_INVALID = 11;

  // The code and message of each status from 1, in the header's order.
  private static final String[][] CODES = {
    {"null_arg", "the engine was passed a null pointer"},
    {"panic", "the engine panicked; the call did not complete"},
    {"io", "the host failed to open, read or write a file"},
    {"invalid_arg", "the engine was passed text that is not UTF-8"},
    {"workbook_unreadable", "the workbook cannot be read; the diagnostics say why"},
    {"sheet_not_found", "no such sheet"},
    {"sheet_ambiguous", "more than one sheet has the name, letter case aside"},
    {"sheet_not_worksheet", "the sheet is not a worksheet"},
    {"sheet_unreadable", "the sheet cannot be read; the diagnostics say why"},
    {"closed", "the rows' book was closed"},
  };

  private StatusDiagnostic() {}

  /** The diagnostic for {@code status}, which a C ABI function returned. */
  static Diagnostic of(int status) {
    return of(status, null, null);
  }

  /**
   * The diagnostic for {@code status}, saying {@code message} in place of the status's own message
   * when it is neither null nor empty (why the host failed), with {@code detail}, the whole of a
   * message that is cut.
   */
  static Diagnostic of(int status, String message, String detail) {
    String code;
    String known;
    if (status >= 1 && status <= CODES.length) {
      code = CODES[status - 1][0];
      known = CODES[status - 1][1];
    } else {
      code = "unknown_status";
      known = "the engine returned status " + status + ", which this package does not know";
    }
    return error(code, message == null || message.isEmpty() ? known : message, detail);
  }

  /** An {@code "error"} diagnostic of the package's own, not from the engine's diagnostics. */
  static Diagnostic error(String code, String message) {
    return new Diagnostic(code, "error", message);
  }

  /** As {@link #error(String, String)}, with the whole of a message that is cut. */
  static Diagnostic error(String code, String message, String detail) {
    return new Diagnostic(code, "error", message, detail);
  }

  /**
   * An {@code "error"} diagnostic of the package's own whose message quotes {@code text}, which the
   * package did not write: {@code say} makes the sentence, of the text {@link Quoted} for the
   * message and of the whole text for the detail, which is null when the two are the same.
   */
  static Diagnostic quoting(String code, String text, UnaryOperator<String> say) {
    String message = say.apply(Quoted.of(text));
    String whole = say.apply(Quoted.whole(text));
    return error(code, message, whole.equals(message) ? null : whole);
  }
}
