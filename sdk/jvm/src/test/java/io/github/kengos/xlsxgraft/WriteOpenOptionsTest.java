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
  void aDateWhoseYearCannotBeWrittenWithFourDigitsThrowsIllegalArgument() {
    assertThrows(IllegalArgumentException.class, () -> none.modified(Instant.MAX));
  }

  private static String open(WriteOpenOptions options) {
    return new String(SessionLines.open(options), StandardCharsets.UTF_8);
  }

  private static String save(WriteOpenOptions options) {
    return new String(SessionLines.save(null, options.modified), StandardCharsets.UTF_8);
  }
}
