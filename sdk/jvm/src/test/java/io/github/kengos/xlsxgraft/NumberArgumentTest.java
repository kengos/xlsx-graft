package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;

class NumberArgumentTest {

  private static final Place PLACE = Place.of("value", "cell A1 of the sheet Data");

  @Test
  void aNumberOfACellIsReturnedAsItIs() {
    for (Number number : new Number[] {(byte) 1, (short) 2, 3, 4L, 1.5f, 2.5d}) {
      assertEquals(number, NumberArgument.cell(number, PLACE));
    }
  }

  @Test
  void aBigDecimalInACellIsRefusedWithTwoWaysToGiveTheNumber() {
    assertEquals(
        "`value` (cell A1 of the sheet Data) is a java.math.BigDecimal; give value.doubleValue(),"
            + " which rounds a number of more than 15 digits, or, as the whole cell,"
            + " Cell.string(value.toPlainString()), which keeps every digit as text",
        refused(new BigDecimal("1.5")));
  }

  @Test
  void aBigIntegerInACellIsRefusedWithTwoWaysToGiveTheNumber() {
    assertEquals(
        "`value` (cell A1 of the sheet Data) is a java.math.BigInteger; give"
            + " value.longValueExact(), which the engine takes up to 2^53, or, as the whole cell,"
            + " Cell.string(value.toString()), which keeps every digit as text",
        refused(BigInteger.TEN));
  }

  @Test
  void anotherNumberInACellIsRefusedAsAnArgumentOfTypeNumberIs() {
    assertEquals(
        "`value` (cell A1 of the sheet Data) is a java.util.concurrent.atomic.AtomicInteger; give a"
            + " Byte, Short, Integer, Long, Float or Double, such as value.doubleValue()",
        refused(new AtomicInteger(1)));
    assertEquals("`value` (cell A1 of the sheet Data) is NaN or infinite", refused(Double.NaN));
  }

  private static String refused(Number number) {
    return assertThrows(IllegalArgumentException.class, () -> NumberArgument.cell(number, PLACE))
        .getMessage();
  }
}
