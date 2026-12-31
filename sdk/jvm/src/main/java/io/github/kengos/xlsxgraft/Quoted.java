// How a message quotes text this package did not write: on one line, without control characters,
// and no longer than LIMIT (of); and all of that text, for a detail, with a surrogate on its own
// replaced by U+FFFD (whole).

package io.github.kengos.xlsxgraft;

final class Quoted {

  // How much of a text a message quotes, in code points.
  private static final int LIMIT = 200;

  private Quoted() {}

  /**
   * {@code text} with each run of the characters of the general category C (control, format,
   * private-use, unassigned and a lone surrogate) and of line and paragraph separators as one
   * space, then its start and {@code ...} when that is longer than the limit. The cut is never
   * through a code point. Which characters are unassigned is the JVM's version of Unicode.
   */
  static String of(String text) {
    StringBuilder line = new StringBuilder();
    int count = 0;
    boolean inRun = false;
    int point;
    for (int at = 0; at < text.length(); at += Character.charCount(point)) {
      point = text.codePointAt(at);
      boolean hidden = hidden(point);
      if (!(hidden && inRun)) {
        if (count == LIMIT) {
          return line.append("...").toString();
        }
        line.appendCodePoint(hidden ? ' ' : point);
        count++;
      }
      inRun = hidden;
    }
    return line.toString();
  }

  /** All of {@code text}, a surrogate on its own replaced by U+FFFD. */
  static String whole(String text) {
    StringBuilder whole = new StringBuilder(text.length());
    text.codePoints()
        .forEach(
            point ->
                whole.appendCodePoint(
                    Character.getType(point) == Character.SURROGATE ? 0xFFFD : point));
    return whole.toString();
  }

  private static boolean hidden(int point) {
    switch (Character.getType(point)) {
      case Character.CONTROL:
      case Character.FORMAT:
      case Character.PRIVATE_USE:
      case Character.SURROGATE:
      case Character.UNASSIGNED:
      case Character.LINE_SEPARATOR:
      case Character.PARAGRAPH_SEPARATOR:
        return true;
      default:
        return false;
    }
  }
}
