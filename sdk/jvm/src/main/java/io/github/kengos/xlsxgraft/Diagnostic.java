package io.github.kengos.xlsxgraft;

import java.util.Collections;
import java.util.Map;
import java.util.Objects;

/**
 * One thing the engine reported about a call.
 *
 * <p>The engine's own diagnostics ({@link Result#diagnostics()} of a read) carry every field of the
 * JSON every host prints. One the package makes from a C ABI status is an {@code "error"} with
 * {@link #args()} and {@link #location()} empty and no {@link #decidedBy()} or {@link #fix()}.
 *
 * <p>A JSON value is a {@code Map<String, Object>} (an object, in its order), a {@code
 * List<Object>}, a {@link String}, a {@link Long} (a whole number a {@code long} holds), a {@link
 * Double} (any other number), a {@link Boolean} or null; none can be changed. Two diagnostics are
 * equal when every field is.
 *
 * <p>{@link #message()} is one short line when it quotes a path, a name, an argument or the
 * operating system's words. {@link #detail()} is then the same message with that text whole, line
 * feeds and control characters included, and null when the message is whole, or when what it cuts
 * is the workbook's or the engine's. It is the engine's {@code error.detail}, or made by the
 * package for a diagnostic of its own, and holds no unpaired surrogate. A diagnostic of {@link
 * Result#diagnostics()} has none ({@code args} {@code "detail"} of some codes is another thing: the
 * workbook's words).
 */
public final class Diagnostic {

  private final String code;
  private final String severity;
  private final String message;
  private final Map<String, Object> args;
  private final Map<String, Object> location;
  private final Map<String, Object> decidedBy;
  private final Object fix;
  private final String detail;

  /** One the package makes: no args, location, rule or fix. */
  Diagnostic(String code, String severity, String message) {
    this(code, severity, message, (String) null);
  }

  /** As {@link #Diagnostic(String, String, String)}, with the whole of a message that is cut. */
  Diagnostic(String code, String severity, String message, String detail) {
    this(
        code,
        severity,
        message,
        Collections.<String, Object>emptyMap(),
        Collections.<String, Object>emptyMap(),
        null,
        null,
        detail);
  }

  Diagnostic(
      String code,
      String severity,
      String message,
      Map<String, Object> args,
      Map<String, Object> location,
      Map<String, Object> decidedBy,
      Object fix) {
    this(code, severity, message, args, location, decidedBy, fix, null);
  }

  private Diagnostic(
      String code,
      String severity,
      String message,
      Map<String, Object> args,
      Map<String, Object> location,
      Map<String, Object> decidedBy,
      Object fix,
      String detail) {
    this.code = code;
    this.severity = severity;
    this.message = message;
    this.args = args;
    this.location = location;
    this.decidedBy = decidedBy;
    this.fix = fix;
    this.detail = detail;
  }

  /**
   * The stable, machine-readable part.
   *
   * @return the code, such as {@code "panic"}
   */
  public String code() {
    return code;
  }

  /**
   * How much it matters.
   *
   * @return {@code "error"}, {@code "warn"} or {@code "notice"}
   */
  public String severity() {
    return severity;
  }

  /**
   * The part for people.
   *
   * @return the message
   */
  public String message() {
    return message;
  }

  /**
   * The whole of {@link #message()}, when that cuts the text it quotes or takes a character from
   * it.
   *
   * @return the message with its text whole, or null
   */
  public String detail() {
    return detail;
  }

  /**
   * The values the message was made from.
   *
   * @return a JSON object, empty for none
   */
  public Map<String, Object> args() {
    return args;
  }

  /**
   * Where in the workbook.
   *
   * @return a JSON object (its {@code part}, cell, ...), empty for none
   */
  public Map<String, Object> location() {
    return location;
  }

  /**
   * The rule that decided it (the JSON's {@code decidedBy}).
   *
   * @return a JSON object, or null when the engine names none
   */
  public Map<String, Object> decidedBy() {
    return decidedBy;
  }

  /**
   * How to fix it.
   *
   * @return a JSON value, or null when the engine says not
   */
  public Object fix() {
    return fix;
  }

  @Override
  public boolean equals(Object other) {
    if (!(other instanceof Diagnostic)) {
      return false;
    }
    Diagnostic that = (Diagnostic) other;
    return code.equals(that.code)
        && severity.equals(that.severity)
        && message.equals(that.message)
        && args.equals(that.args)
        && location.equals(that.location)
        && Objects.equals(decidedBy, that.decidedBy)
        && Objects.equals(fix, that.fix)
        && Objects.equals(detail, that.detail);
  }

  @Override
  public int hashCode() {
    return Objects.hash(code, severity, message, args, location, decidedBy, fix, detail);
  }

  @Override
  public String toString() {
    return code + ": " + message;
  }
}
