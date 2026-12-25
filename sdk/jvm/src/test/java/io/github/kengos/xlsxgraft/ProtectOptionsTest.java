// ProtectOptions, tested by the protectSheet ops that Writer's public entry points send.

package io.github.kengos.xlsxgraft;

import static io.github.kengos.xlsxgraft.WriterTest.map;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.time.LocalDate;
import java.util.Arrays;
import java.util.Collections;
import java.util.Map;
import org.junit.jupiter.api.Test;

class ProtectOptionsTest {

  private final WriteSpy spy = new WriteSpy();

  @Test
  void eachMethodReturnsANewValueAndALaterCallReplacesOrRemovesAKey() {
    ProtectOptions password = ProtectOptions.none().password("a");
    Map<String, Object> allow = map("format_cells", true);
    ProtectOptions all = password.password("b").salt("s").spinCount(2).allow(allow);
    ProtectOptions removed = all.salt(null).spinCount(null).allow(null);
    allow.put("sort", true);

    spy.writer()
        .createBytes(
            session -> {
              session.addSheet("S");
              session.protectSheet("S", password);
              session.protectSheet("S", removed);
              session.protectSheet("S", all);
            });

    assertEquals(
        Arrays.asList(
            "{\"op\":\"create\"}",
            "{\"op\":\"addSheet\",\"name\":\"S\"}",
            "{\"op\":\"protectSheet\",\"sheet\":\"S\",\"password\":\"a\"}",
            "{\"op\":\"protectSheet\",\"sheet\":\"S\",\"password\":\"b\"}",
            "{\"op\":\"protectSheet\",\"sheet\":\"S\",\"password\":\"b\",\"salt\":\"s\","
                + "\"spinCount\":2,\"allow\":{\"formatCells\":true}}",
            "{\"op\":\"save\"}"),
        spy.lines());
  }

  @Test
  void aMapValueOfATypeNotTakenIsRefusedByAllow() {
    IllegalArgumentException refused =
        assertThrows(
            IllegalArgumentException.class,
            () ->
                ProtectOptions.none()
                    .allow(Collections.singletonMap("sort", LocalDate.of(2026, 1, 1))));

    assertEquals(
        "`allow.sort` is a java.time.LocalDate; a value of a map is null, a String, a Boolean, a"
            + " Byte, Short, Integer, Long, Float or Double, a Map or a List",
        refused.getMessage());
  }

  @Test
  void protectOptionsHasOnlyThePublicMethodsListed() {
    assertEquals(
        Arrays.asList(
            "public ProtectOptions ProtectOptions.allow(java.util.Map<java.lang.String, ?>)",
            "public ProtectOptions ProtectOptions.password(java.lang.String)",
            "public ProtectOptions ProtectOptions.salt(java.lang.String)",
            "public ProtectOptions ProtectOptions.spinCount(java.lang.Integer)",
            "public static ProtectOptions ProtectOptions.none()"),
        WriteOutputs.publicMethods(ProtectOptions.class));
  }
}
