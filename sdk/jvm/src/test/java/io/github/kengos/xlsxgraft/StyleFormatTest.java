// StyleFormat, tested by the style ops that Writer's public entry points send.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.math.BigDecimal;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class StyleFormatTest {

  private final WriteSpy spy = new WriteSpy();

  @Test
  void eachMethodReturnsANewValueAndALaterCallReplacesOrRemovesAKey() {
    StyleFormat bold = StyleFormat.none().font(map("bold", true));
    StyleFormat italic = bold.font(map("italic", true));
    StyleFormat formatted = bold.numberFormat("0.0").numberFormat("0.00");
    StyleFormat removed =
        formatted
            .fill(map("pattern", "solid"))
            .border(map())
            .alignment(map())
            .protection(map())
            .font(null)
            .fill(null)
            .border(null)
            .alignment(null)
            .protection(null);

    send(StyleFormat.none(), bold, italic, formatted, removed, formatted.numberFormat(null));

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"style\",\"name\":\"S\"}",
            "{\"op\":\"style\",\"name\":\"S\",\"font\":{\"bold\":true}}",
            "{\"op\":\"style\",\"name\":\"S\",\"font\":{\"italic\":true}}",
            "{\"op\":\"style\",\"name\":\"S\",\"font\":{\"bold\":true},\"numberFormat\":\"0.00\"}",
            "{\"op\":\"style\",\"name\":\"S\",\"numberFormat\":\"0.00\"}",
            "{\"op\":\"style\",\"name\":\"S\",\"font\":{\"bold\":true}}",
            "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void theMapGivenIsCopiedAndNotChanged() {
    Map<String, Object> edge = map("line_style", "thin");
    Map<String, Object> border = map("left", edge, "list_of", new ArrayList<>(Arrays.asList(1)));
    StyleFormat format = StyleFormat.none().border(border);
    Map<String, Object> given = new LinkedHashMap<>(border);

    edge.put("color", "#000000");
    border.put("right", map());
    send(format);

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"style\",\"name\":\"S\","
                + "\"border\":{\"left\":{\"lineStyle\":\"thin\"},\"listOf\":[1]}}",
            "{\"op\":\"save\"}"),
        spy.lines());
    assertEquals(map("line_style", "thin", "color", "#000000"), given.get("left"));
    assertEquals(Arrays.asList("left", "list_of", "right"), new ArrayList<>(border.keySet()));
  }

  @Test
  void aMapValueOfATypeNotTakenOrNaNIsRefusedByTheMethodGivenTheMap() {
    List<String> thrown = new ArrayList<>();
    for (Runnable call :
        Arrays.<Runnable>asList(
            () -> StyleFormat.none().font(map("size", BigDecimal.TEN)),
            () -> StyleFormat.none().fill(map("foreground", LocalDate.of(2026, 1, 1))),
            () -> StyleFormat.none().border(map("left", new HashSet<>())),
            () -> StyleFormat.none().alignment(map("indent", Double.NaN)),
            () -> StyleFormat.none().protection(map("locked", new Object[0])))) {
      thrown.add(assertThrows(IllegalArgumentException.class, call::run).getMessage());
    }

    String tail =
        "; a value of a map is null, a String, a Boolean, a Byte, Short, Integer, Long, Float or"
            + " Double, a Map or a List";
    assertEquals(
        Arrays.asList(
            "`font.size` is a java.math.BigDecimal; give a Byte, Short, Integer, Long, Float or"
                + " Double, such as font.size.doubleValue()",
            "`fill.foreground` is a java.time.LocalDate" + tail,
            "`border.left` is a java.util.HashSet" + tail,
            "`alignment.indent` is NaN or infinite",
            "`protection.locked` is a java.lang.Object[]" + tail),
        thrown);
  }

  @Test
  void styleFormatHasOnlyThePublicMethodsListed() {
    assertEquals(
        Arrays.asList(
            "public StyleFormat StyleFormat.alignment(java.util.Map<java.lang.String, ?>)",
            "public StyleFormat StyleFormat.border(java.util.Map<java.lang.String, ?>)",
            "public StyleFormat StyleFormat.fill(java.util.Map<java.lang.String, ?>)",
            "public StyleFormat StyleFormat.font(java.util.Map<java.lang.String, ?>)",
            "public StyleFormat StyleFormat.numberFormat(java.lang.String)",
            "public StyleFormat StyleFormat.protection(java.util.Map<java.lang.String, ?>)",
            "public static StyleFormat StyleFormat.none()"),
        WriteOutputs.publicMethods(StyleFormat.class));
  }

  private void send(StyleFormat... formats) {
    spy.writer()
        .createBytes(
            session -> {
              for (StyleFormat format : formats) {
                session.style("S", format);
              }
            });
  }
}
