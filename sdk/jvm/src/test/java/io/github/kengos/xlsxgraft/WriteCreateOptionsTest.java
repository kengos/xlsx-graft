// The create and save lines written for each option.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.time.Instant;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;

class WriteCreateOptionsTest {

  private final WriteCreateOptions none = WriteCreateOptions.none();

  @Test
  void eachMethodReturnsANewValueAndLeavesTheOneItWasCalledOn() {
    none.defaultFont("Arial", 10)
        .defaultRowHeight(20)
        .created(Instant.EPOCH)
        .modified(Instant.EPOCH)
        .rules(VerifyRules.none().failOn("warn"));

    assertEquals("{\"op\":\"create\"}", create(none));
    assertEquals("{\"op\":\"save\"}", save(none));
  }

  @Test
  void aNullDateHeightOrRulesIsNotSent() {
    WriteCreateOptions options =
        none.defaultRowHeight(20)
            .created(Instant.EPOCH)
            .modified(Instant.EPOCH)
            .rules(VerifyRules.none().failOn("warn"))
            .defaultRowHeight(null)
            .created(null)
            .modified(null)
            .rules(null);

    assertEquals("{\"op\":\"create\"}", create(options));
    assertEquals("{\"op\":\"save\"}", save(options));
    assertEquals("{\"op\":\"create\"}", create(none.rules(VerifyRules.none())));
  }

  @Test
  void theRulesGivenLastReplaceTheRulesGivenBefore() {
    WriteCreateOptions options =
        none.rules(VerifyRules.none().failOn("warn"))
            .rules(VerifyRules.none().bestEffort(Arrays.asList("excel 2016")));

    assertEquals(
        "{\"op\":\"create\",\"rules\":{\"bestEffort\":[\"excel 2016\"]}}", create(options));
  }

  @Test
  void aFontOrARowHeightAloneMakesADefaultOfThatKeyAlone() {
    assertEquals(
        "{\"op\":\"create\",\"default\":{\"font\":{\"name\":\"Arial\",\"size\":10.5}}}",
        create(none.defaultFont("Arial", 10.5f)));
    assertEquals(
        "{\"op\":\"create\",\"default\":{\"rowHeight\":30}}", create(none.defaultRowHeight(30L)));
  }

  @Test
  void aNullFontNameOrSizeThrowsNullPointer() {
    NullPointerException name =
        assertThrows(NullPointerException.class, () -> none.defaultFont(null, 10));
    NullPointerException size =
        assertThrows(NullPointerException.class, () -> none.defaultFont("Arial", null));

    assertEquals("name", name.getMessage());
    assertEquals("size", size.getMessage());
  }

  @Test
  void aNumberOfAnotherTypeThrowsIllegalArgumentNamingTheArgument() {
    IllegalArgumentException size =
        assertThrows(
            IllegalArgumentException.class,
            () -> none.defaultFont("Arial", new BigDecimal("10.5")));

    assertEquals(
        "`size` is a java.math.BigDecimal; give a Byte, Short, Integer, Long, Float or Double,"
            + " such as size.doubleValue()",
        size.getMessage());
    assertEquals(
        "`height` is a java.math.BigInteger; give a Byte, Short, Integer, Long, Float or Double,"
            + " such as height.longValueExact()",
        assertThrows(IllegalArgumentException.class, () -> none.defaultRowHeight(BigInteger.TEN))
            .getMessage());
    for (Number height :
        new Number[] {
          BigInteger.TEN,
          new AtomicInteger(1),
          Double.NaN,
          Double.POSITIVE_INFINITY,
          Float.NEGATIVE_INFINITY
        }) {
      assertThrows(IllegalArgumentException.class, () -> none.defaultRowHeight(height));
    }
  }

  @Test
  void aDateIsWrittenInUtcWithAFractionOfASecondCutOffTowardThePast() {
    WriteCreateOptions options =
        none.created(Instant.parse("1969-12-31T23:59:59.900Z"))
            .modified(Instant.parse("2026-01-02T03:04:05.999999999Z"));

    assertEquals(
        "{\"op\":\"save\",\"properties\":{\"created\":\"1969-12-31T23:59:59Z\","
            + "\"modified\":\"2026-01-02T03:04:05Z\"}}",
        save(options));
  }

  @Test
  void theDatesOfTheYears1To9999InUtcAreTakenAndTheDatesOutsideThemAreRefused() {
    Instant first = Instant.parse("0001-01-01T00:00:00Z");
    Instant last = Instant.parse("9999-12-31T23:59:59.999999999Z");
    WriteCreateOptions options = none.created(first).modified(last);

    assertEquals(
        "{\"op\":\"save\",\"properties\":{\"created\":\"0001-01-01T00:00:00Z\","
            + "\"modified\":\"9999-12-31T23:59:59Z\"}}",
        save(options));
    Instant before = first.minusNanos(1);
    Instant after = last.plusNanos(1);
    Instant yearZero = Instant.parse("0000-01-01T00:00:00Z");
    for (Instant at : new Instant[] {yearZero, before, after, Instant.MIN, Instant.MAX}) {
      assertThrows(IllegalArgumentException.class, () -> none.created(at));
      assertThrows(IllegalArgumentException.class, () -> none.modified(at));
    }
    assertEquals(
        "`at` is 0000-12-31T23:59:59.999999999Z, whose year in UTC is not from 1 to 9999",
        assertThrows(IllegalArgumentException.class, () -> none.created(before)).getMessage());
    assertEquals(
        "`at` is +10000-01-01T00:00:00Z, whose year in UTC is not from 1 to 9999",
        assertThrows(IllegalArgumentException.class, () -> none.modified(after)).getMessage());
  }

  private static String create(WriteCreateOptions options) {
    return new String(SessionLines.create(options), StandardCharsets.UTF_8);
  }

  private static String save(WriteCreateOptions options) {
    return new String(SessionLines.save(options.created, options.modified), StandardCharsets.UTF_8);
  }
}
