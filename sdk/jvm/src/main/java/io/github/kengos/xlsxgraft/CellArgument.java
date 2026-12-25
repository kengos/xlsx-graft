// The check of the arguments of Cell that take an Object: the value of Cell.value and the result of
// Cell.formula. Both take only null, a String, a Boolean or a number.

package io.github.kengos.xlsxgraft;

final class CellArgument {

  private static final String TAKEN =
      "null, a String, a Boolean, a Byte, Short, Integer, Long, Float or Double";

  private static final String RESULT_TAKES = "the result of a formula is " + TAKEN;

  private CellArgument() {}

  /**
   * {@code value}, when {@code Cell.value} takes the value.
   *
   * @throws IllegalArgumentException the value is of another type, NaN or infinite
   */
  static Object value(Object value) {
    Place place = Place.of("value");
    if (value instanceof Number) {
      return NumberArgument.cell((Number) value, place);
    }
    return scalar(
        value,
        place,
        "Cell.value takes " + TAKEN,
        "; give a LocalDate, LocalTime, LocalDateTime or Duration to the op method itself, or use"
            + " Cell.date and the like");
  }

  /**
   * {@code result}, when a formula takes the value as its result. The message for a BigDecimal or a
   * BigInteger does not name Cell.string: a formula takes no tagged cell as its result.
   *
   * @throws IllegalArgumentException the result is of another type, NaN or infinite
   */
  static Object result(Object result) {
    Place place = Place.of("result");
    if (result instanceof Number) {
      return NumberArgument.checked((Number) result, place);
    }
    return scalar(result, place, RESULT_TAKES, "");
  }

  /** The exception for {@code result}, a value of a type a formula does not take as its result. */
  static IllegalArgumentException refusedResult(Object result, Place place) {
    return refused(result, place, RESULT_TAKES, "");
  }

  private static Object scalar(Object value, Place place, String taken, String hint) {
    if (value == null || value instanceof String || value instanceof Boolean) {
      return value;
    }
    throw refused(value, place, taken, hint);
  }

  private static IllegalArgumentException refused(
      Object value, Place place, String taken, String hint) {
    return new IllegalArgumentException(
        place.subject() + " is a " + value.getClass().getTypeName() + "; " + taken + hint);
  }
}
