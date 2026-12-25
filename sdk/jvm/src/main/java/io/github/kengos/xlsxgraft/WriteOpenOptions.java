package io.github.kengos.xlsxgraft;

import java.time.Instant;

/**
 * The optional arguments of {@link Writer#open} and {@link Writer#openBytes}. A value of this class
 * does not change: each method returns a new one.
 *
 * <pre>{@code
 * WriteOpenOptions options = WriteOpenOptions.none().modified(Instant.now());
 * }</pre>
 */
public final class WriteOpenOptions {

  private static final WriteOpenOptions NONE = new WriteOpenOptions(null, null);

  final Instant modified;
  final VerifyRules rules;

  private WriteOpenOptions(Instant modified, VerifyRules rules) {
    this.modified = modified;
    this.rules = rules;
  }

  /**
   * The options with nothing given.
   *
   * @return options that pass nothing to the engine
   */
  public static WriteOpenOptions none() {
    return NONE;
  }

  /**
   * These options with the workbook's modified date, written in UTC to the second (a fraction of a
   * second is cut off).
   *
   * @param at the date; null to give none
   * @return the new options
   * @throws IllegalArgumentException the year of {@code at} cannot be written with four digits
   */
  public WriteOpenOptions modified(Instant at) {
    return new WriteOpenOptions(at == null ? null : WriteDates.checked(at, "at"), rules);
  }

  /**
   * These options with the rules of the session, which replace the rules given before.
   *
   * @param rules the rules; null to give none
   * @return the new options
   */
  public WriteOpenOptions rules(VerifyRules rules) {
    return new WriteOpenOptions(modified, rules);
  }
}
