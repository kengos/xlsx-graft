// The check of an argument of type Number: only the boxed primitive number types are taken. A
// BigDecimal with more digits than a double holds would be rounded by the engine without a
// diagnostic. A BigInteger is refused too: only WriteSession.rawOp and the policy take one.

package io.github.kengos.xlsxgraft;

final class NumberArgument {

  private NumberArgument() {}

  /**
   * {@code value}, when it is a Byte, Short, Integer or Long, or a Float or Double that is finite.
   *
   * @param value the number, not null
   * @param place the position of the number in the caller's argument, for the exception
   * @throws IllegalArgumentException the number is of another type, NaN or infinite
   */
  static Number checked(Number value, Place place) {
    if (value instanceof Byte
        || value instanceof Short
        || value instanceof Integer
        || value instanceof Long) {
      return value;
    }
    if (!(value instanceof Float || value instanceof Double)) {
      throw new IllegalArgumentException(
          place.subject()
              + " is a "
              + value.getClass().getName()
              + "; give a Byte, Short, Integer, Long, Float or Double, such as "
              + place
              + ".doubleValue()");
    }
    double number = value.doubleValue();
    if (Double.isNaN(number) || Double.isInfinite(number)) {
      throw new IllegalArgumentException(place.subject() + " is NaN or infinite");
    }
    return value;
  }
}
