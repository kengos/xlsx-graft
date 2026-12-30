// The text of the caller in the message of an exception of the write methods: a path and the
// context
// after it are each on one line, without control characters, and cut at 200 characters.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.QuotedTest.times;
import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.Collections;
import java.util.List;
import java.util.function.Consumer;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

class QuotedMessagesTest {

  private static final String NAN = " is NaN or infinite";

  private static final String LONG = times("表", 300);

  @Test
  void aKeyOfAMapOfAStyleIsOnOneLineAndCut() {
    assertEquals("`font.a b`" + NAN, font("a\nb"));
    assertEquals("`font. a [31m b c `" + NAN, font(" a\u001b[31m\u202eb\u2028c "));
    String x195 = times("x", 195);
    assertEquals("`font." + x195 + "`" + NAN, font(x195));
    assertEquals("`font." + x195 + "...`" + NAN, font(x195 + "y"));
    assertEquals("`font." + times("x", 194) + "😀...`" + NAN, font(times("x", 194) + "😀y"));
    assertEquals("`font." + times("表", 195) + "...`" + NAN, font(LONG));
  }

  @Test
  void aKeyOfAMapOfAProtectionIsOnOneLine() {
    assertEquals(
        "`allow.a b`" + NAN, refused(() -> ProtectOptions.none().allow(map("a\r\nb", Double.NaN))));
  }

  @Test
  void theSheetAndTheCellOfACellOpAreOnOneLineAndCut() {
    assertEquals("`value` (cell A 1 of the sheet a b)" + NAN, cell("a\nb", "A\t1", Double.NaN));
    // "cell A1 of the sheet " is 21 characters.
    String x179 = times("x", 179);
    assertEquals("`value` (cell A1 of the sheet " + x179 + ")" + NAN, cell(x179, "A1", Double.NaN));
    assertEquals(
        "`value` (cell A1 of the sheet " + x179 + "...)" + NAN, cell(x179 + "y", "A1", Double.NaN));
    assertEquals(
        "`value` (cell A1 of the sheet " + times("x", 178) + "😀...)" + NAN,
        cell(times("x", 178) + "😀y", "A1", Double.NaN));
  }

  @Test
  void thePathAndTheContextAreCutEachOnItsOwn() {
    assertEquals(
        "`rows[0][0]." + times("表", 189) + "...` (the sheet " + times("表", 190) + "...)" + NAN,
        refused(session -> session.rows(LONG, one(new Object[] {map(LONG, Double.NaN)}))));
  }

  @Test
  void aPathIsCutAsAWholeNotKeyByKey() {
    Object value = Double.NaN;
    for (int i = 0; i < 50; i++) {
      value = map("abcd", value);
    }
    Object nested = value;
    assertEquals(
        "`font." + times("abcd.", 39) + "...`" + NAN,
        refused(() -> StyleFormat.none().font(map("abcd", nested))));
  }

  @Test
  void theSheetAndTheKeysOfRowsAndColumnsAreOnOneLine() {
    assertEquals(
        "`rows[0].a b` (the sheet c d)" + NAN,
        refused(session -> session.rows("c\nd", one(map("a\nb", Double.NaN)))));
    assertEquals(
        "`columns[0].a b` (the sheet c d)" + NAN,
        refused(
            session ->
                session.rows(
                    "c\nd",
                    one(new Object[0]),
                    Collections.singletonList(map("a\nb", Double.NaN)))));
  }

  @Test
  void theHintForANumberRepeatsThePathOnOneLine() {
    assertEquals(
        "`font.a b` is a java.math.BigInteger; give a Byte, Short, Integer, Long, Float or Double,"
            + " such as font.a b.longValueExact()",
        refused(() -> StyleFormat.none().font(map("a\nb", BigInteger.ONE))));
    assertEquals(
        "`rows[0][0].a b` (the sheet S) is a java.math.BigInteger; give"
            + " rows[0][0].a b.longValueExact(), which the engine takes up to 2^53, or, as the"
            + " whole cell, Cell.string(rows[0][0].a b.toString()), which keeps every digit as"
            + " text",
        refused(session -> session.rows("S", one(new Object[] {map("a\nb", BigInteger.ONE)}))));
    assertEquals(
        "`rows[0][0].a b` (the sheet S) is a java.math.BigDecimal; give"
            + " rows[0][0].a b.doubleValue(), which rounds a number of more than 15 digits, or,"
            + " as the whole cell, Cell.string(rows[0][0].a b.toPlainString()), which keeps"
            + " every digit as text",
        refused(session -> session.rows("S", one(new Object[] {map("a\nb", BigDecimal.ONE)}))));
    assertEquals(
        "`value` (cell A1 of the sheet a b) is a java.math.BigInteger; give value.longValueExact(),"
            + " which the engine takes up to 2^53, or, as the whole cell,"
            + " Cell.string(value.toString()), which keeps every digit as text",
        cell("a\nb", "A1", BigInteger.ONE));
  }

  @Test
  void theHintForAValueOfAnotherTypeRepeatsThePathOnOneLine() {
    String start = "`rows[0].a b` (the sheet S) is a ";
    Row row = new Row(1, Collections.emptyList());
    assertEquals(
        "`rows[0]` (the sheet a b) is a io.github.kengos.xlsxgraft.Row; a row is an Object[] or an"
            + " Iterable of cells, or a Map with row, height and cells; give rows[0].values()",
        refused(session -> session.rows("a\nb", one(row))));
    String message = refused(session -> session.rows("S", one(new Object[] {map("a\nb", 'c')})));
    assertEquals(
        "`rows[0][0].a b` (the sheet S) is a java.lang.Character; a value of a map is null, a"
            + " String, a Boolean, a Byte, Short, Integer, Long, Float or Double, a Map or a List",
        message);
    assertEquals(
        start
            + "java.lang.Character; a value of a map is null, a String, a Boolean, a Byte, Short,"
            + " Integer, Long, Float or Double, a Map or a List",
        refused(session -> session.rows("S", one(map("a\nb", 'c')))));
  }

  @Test
  void theHintOfACellRefusalRepeatsThePathOnOneLine() {
    assertEquals(
        "`value` (cell A1 of the sheet a b) is a java.lang.Character; a cell is null, a String, a"
            + " Boolean, a Byte, Short, Integer, Long, Float or Double, a LocalDate, LocalTime,"
            + " LocalDateTime, OffsetDateTime, ZonedDateTime or Duration, a CellError or a Map (a"
            + " tagged cell, as Cell.date and the like return); give value.toString()",
        cell("a\nb", "A1", 'c'));
    assertEquals(
        "`rows[0][0].a b` (the sheet S) is a java.time.LocalDate; a date, a time, a Duration"
            + " and a CellError are not converted inside a map; give rows[0][0].a b as the"
            + " cell's value itself, or write the text in a tagged cell, such as"
            + " Cell.date(\"2026-12-15\")",
        refused(
            session ->
                session.rows(
                    "S", one(new Object[] {map("a\nb", java.time.LocalDate.of(2026, 12, 15))}))));
  }

  private static List<Object> one(Object row) {
    return Collections.singletonList(row);
  }

  private static String font(String key) {
    return refused(() -> StyleFormat.none().font(map(key, Double.NaN)));
  }

  private static String cell(String sheet, String at, Object value) {
    return refused(session -> session.cell(sheet, at, value));
  }

  private static String refused(Executable call) {
    return assertThrows(IllegalArgumentException.class, call).getMessage();
  }

  // What `call` throws inside the build of a write.
  private static String refused(Consumer<WriteSession> call) {
    String[] message = new String[1];
    new WriteSpy()
        .writer()
        .createBytes(session -> message[0] = refused(() -> call.accept(session)));
    return message[0];
  }
}
