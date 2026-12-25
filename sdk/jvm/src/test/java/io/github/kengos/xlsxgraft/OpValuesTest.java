package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class OpValuesTest {

  private static final String TAKEN =
      "; a value of a map is null, a String, a Boolean, a Byte, Short, Integer, Long, Float or"
          + " Double, a Map or a List";

  @Test
  void theKeysAtEveryDepthAreSentInCamelCaseAndTheValuesAreNotChanged() {
    Map<String, Object> inner = map("font_size", null, "a_b", "c_d");
    Map<String, Object> given =
        map(
            "row_height",
            1.5,
            "all_of",
            Arrays.<Object>asList(inner, true, map("deep_key", inner)));

    assertEquals(
        "{\"rowHeight\":1.5,\"allOf\":[{\"fontSize\":null,\"aB\":\"c_d\"},true,"
            + "{\"deepKey\":{\"fontSize\":null,\"aB\":\"c_d\"}}]}",
        written(given));
  }

  @Test
  void anUnderscoreIsLeftOutBeforeALowercaseAsciiLetterOrAnAsciiDigitAlone() {
    assertEquals("{\"a1\":0}", written(map("a_1", 0)));
    assertEquals("{\"aZ\":0}", written(map("a_z", 0)));
    assertEquals("{\"a0\":0}", written(map("a_0", 0)));
    assertEquals("{\"a9\":0}", written(map("a_9", 0)));
    for (String kept : new String[] {"a_{", "a_`", "a_/", "a_:", "a_A"}) {
      assertEquals("{\"" + kept + "\":0}", written(map(kept, 0)));
    }
    assertEquals("{\"A\":0}", written(map("_a", 0)));
    assertEquals("{\"a_B\":0}", written(map("a__b", 0)));
    assertEquals("{\"a_\":0}", written(map("a_", 0)));
    assertEquals("{\"a_B\":0}", written(map("a_B", 0)));
    assertEquals("{\"a_é\":0}", written(map("a_é", 0)));
    assertEquals("{\"rowHeight\":0}", written(map("rowHeight", 0)));
  }

  @Test
  void theLaterValueStaysWhenTwoKeysAreTheSameInCamelCase() {
    assertEquals("{\"rowHeight\":2}", written(map("row_height", 1, "rowHeight", 2)));
    assertEquals("{\"rowHeight\":1}", written(map("rowHeight", 2, "row_height", 1)));
  }

  @Test
  void theMapAndTheListOfTheCallerAreReadAndNotChanged() {
    List<Object> list = Collections.singletonList((Object) map("a_b", 1));
    Map<String, Object> given = Collections.unmodifiableMap(map("c_d", list));

    Map<String, Object> copy = OpValues.map(given, Place.of("value"));
    copy.put("added", 1);

    assertEquals("{cD=[{aB=1}], added=1}", copy.toString());
    assertEquals("{c_d=[{a_b=1}]}", given.toString());
  }

  @Test
  void theMembersAreGivenTheKeyInCamelCaseAndThePositionOfTheKeyOfTheCaller() {
    Map<String, Object> members =
        OpValues.members(
            map("a_b", 1),
            Place.of("rows").element(0),
            (key, value, place) -> key + " " + value + " " + place);

    assertEquals("{\"aB\":\"aB 1 rows[0].a_b\"}", JsonWriter.write(members));
  }

  @Test
  void aKeyThatIsNotAStringIsRefused() {
    assertEquals(
        "`value` has a key that is not a String", refused(Collections.singletonMap(1, "a")));
    assertEquals(
        "`value.a_list[0]` has a key that is not a String",
        refused(map("a_list", Arrays.asList(Collections.singletonMap(null, 1)))));
  }

  @Test
  void aValueOfATypeAMapMayNotHoldIsRefusedWithItsPosition() {
    assertEquals(
        "`value.row_height` is a java.math.BigDecimal; give a Byte, Short, Integer, Long, Float or"
            + " Double, such as value.row_height.doubleValue()",
        refused(map("row_height", BigDecimal.ONE)));
    assertEquals("`value.a` is NaN or infinite", refused(map("a", Float.POSITIVE_INFINITY)));
    assertEquals(
        "`value.a[1]` is a java.time.LocalDate" + TAKEN,
        refused(map("a", Arrays.<Object>asList(1, LocalDate.of(2026, 12, 15)))));
    assertEquals("`value.a` is a java.lang.Object[]" + TAKEN, refused(map("a", new Object[0])));
    assertEquals("`value.a` is a java.util.HashSet" + TAKEN, refused(map("a", new HashSet<>())));
  }

  @Test
  void aBigIntegerInAMapOrAListIsRefused() {
    assertEquals(
        "`value.a` is a java.math.BigInteger; give a Byte, Short, Integer, Long, Float or Double,"
            + " such as value.a.longValueExact()",
        refused(map("a", BigInteger.ONE)));
    assertEquals(
        "`value.a[0]` is a java.math.BigInteger; give a Byte, Short, Integer, Long, Float or"
            + " Double, such as value.a[0].longValueExact()",
        refused(map("a", Collections.singletonList(BigInteger.ONE))));
  }

  @Test
  void aMapOrAListThatContainsItselfIsRefused() {
    Map<String, Object> map = new LinkedHashMap<>();
    map.put("a", map);
    List<Object> list = new ArrayList<>();
    list.add(list);

    assertEquals("the JSON nests deeper than 64", refused(map));
    assertEquals("the JSON nests deeper than 64", refused(map("a", list)));
  }

  @Test
  void theDeepestNestingJsonWriterWritesIsTakenAndOneLevelMoreIsRefused() {
    Object deepest = OpValues.value(nested(64), Place.of("value"));

    // 64 maps and lists: a map, 31 times a list that holds a map, and the empty list inside all.
    String written = "{\"a\":" + repeat("[{\"a\":", 31) + "[]" + repeat("}]", 31) + "}";
    assertEquals(written, JsonWriter.write(deepest));
    assertEquals(
        "the JSON nests deeper than 64",
        assertThrows(
                IllegalArgumentException.class, () -> OpValues.value(nested(65), Place.of("value")))
            .getMessage());
  }

  private static String repeat(String text, int times) {
    return String.join("", Collections.nCopies(times, text));
  }

  // `depth` lists and maps, one inside another; the innermost is empty.
  private static Object nested(int depth) {
    Object value = new ArrayList<>();
    for (int level = 1; level < depth; level++) {
      value = level % 2 == 0 ? Collections.singletonList(value) : map("a", value);
    }
    return value;
  }

  private static Map<String, Object> map(Object... pairs) {
    Map<String, Object> map = new LinkedHashMap<>();
    for (int at = 0; at < pairs.length; at += 2) {
      map.put((String) pairs[at], pairs[at + 1]);
    }
    return map;
  }

  private static String written(Map<?, ?> map) {
    return JsonWriter.write(OpValues.map(map, Place.of("value")));
  }

  private static String refused(Map<?, ?> map) {
    return assertThrows(IllegalArgumentException.class, () -> OpValues.map(map, Place.of("value")))
        .getMessage();
  }
}
