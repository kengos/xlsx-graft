// The dates of a write session: the engine takes YYYY-MM-DDThh:mm:ssZ.

package io.github.kengos.xlsxgraft;

import java.time.Instant;
import java.time.LocalDateTime;
import java.time.ZoneOffset;

final class WriteDates {

  private static final Instant FIRST = LocalDateTime.of(1, 1, 1, 0, 0).toInstant(ZoneOffset.UTC);
  private static final Instant END = LocalDateTime.of(10000, 1, 1, 0, 0).toInstant(ZoneOffset.UTC);

  private WriteDates() {}

  /**
   * {@code at}, when its year in UTC is from 1 to 9999.
   *
   * @param name the argument's name, for the exception
   * @throws IllegalArgumentException the year is before 1 or after 9999
   */
  static Instant checked(Instant at, String name) {
    if (at.isBefore(FIRST) || !at.isBefore(END)) {
      throw new IllegalArgumentException(
          "`" + name + "` is " + at + ", whose year in UTC is not from 1 to 9999");
    }
    return at;
  }

  /** {@code at} to the second, a fraction of a second cut off toward the past. */
  static String text(Instant at) {
    return Instant.ofEpochSecond(at.getEpochSecond()).toString();
  }
}
