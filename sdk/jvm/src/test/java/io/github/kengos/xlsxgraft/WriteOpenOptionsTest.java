// The open and save lines written for each option.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.nio.charset.StandardCharsets;
import java.time.Instant;
import org.junit.jupiter.api.Test;

class WriteOpenOptionsTest {

  private final WriteOpenOptions none = WriteOpenOptions.none();

  @Test
  void eachMethodReturnsANewValueAndANullArgumentIsNotSent() {
    WriteOpenOptions given =
        none.modified(Instant.parse("2026-01-02T03:04:05.5Z"))
            .rules(VerifyRules.none().failOn("warn"));
    WriteOpenOptions removed = given.modified(null).rules(null);

    assertEquals("{\"op\":\"open\",\"rules\":{\"failOn\":\"warn\"}}", open(given));
    assertEquals(
        "{\"op\":\"save\",\"properties\":{\"modified\":\"2026-01-02T03:04:05Z\"}}", save(given));
    for (WriteOpenOptions empty : new WriteOpenOptions[] {none, removed}) {
      assertEquals("{\"op\":\"open\"}", open(empty));
      assertEquals("{\"op\":\"save\"}", save(empty));
    }
  }

  @Test
  void aDateOfAYearOutside1To9999InUtcThrowsIllegalArgument() {
    Instant first = Instant.parse("0001-01-01T00:00:00Z");
    Instant last = Instant.parse("9999-12-31T23:59:59.999999999Z");

    assertEquals(
        "{\"op\":\"save\",\"properties\":{\"modified\":\"0001-01-01T00:00:00Z\"}}",
        save(none.modified(first)));
    assertEquals(
        "{\"op\":\"save\",\"properties\":{\"modified\":\"9999-12-31T23:59:59Z\"}}",
        save(none.modified(last)));
    for (Instant at : new Instant[] {first.minusNanos(1), last.plusNanos(1), Instant.MAX}) {
      assertThrows(IllegalArgumentException.class, () -> none.modified(at));
    }
    IllegalArgumentException error =
        assertThrows(IllegalArgumentException.class, () -> none.modified(first.minusNanos(1)));
    assertEquals(
        "`at` is 0000-12-31T23:59:59.999999999Z, whose year in UTC is not from 1 to 9999",
        error.getMessage());
  }

  private static String open(WriteOpenOptions options) {
    return new String(SessionLines.open(options), StandardCharsets.UTF_8);
  }

  private static String save(WriteOpenOptions options) {
    return new String(SessionLines.save(null, options.modified), StandardCharsets.UTF_8);
  }
}
