package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class PlaceTest {

  @Test
  void anArgumentIsNamedByItsName() {
    Place place = Place.of("value");

    assertEquals("value", place.toString());
    assertEquals("`value`", place.subject());
    assertEquals(0, place.depth());
  }

  @Test
  void anElementAndAKeyAreWrittenAfterThePositionThatHoldsThem() {
    Place rows = Place.of("rows");
    Place cell = rows.element(3).element(2);
    Place height = rows.element(3).key("height");

    assertEquals("rows[3][2]", cell.toString());
    assertEquals("`rows[3][2]`", cell.subject());
    assertEquals("rows[3].height", height.toString());
    assertEquals(2, cell.depth());
    assertEquals(2, height.depth());
    assertEquals("rows", rows.toString());
  }

  @Test
  void theContextIsWrittenAfterThePathInTheSubjectAlone() {
    Place place = Place.of("value", "cell A1 of the sheet Data").key("a").element(0);

    assertEquals("value.a[0]", place.toString());
    assertEquals("`value.a[0]` (cell A1 of the sheet Data)", place.subject());
  }
}
