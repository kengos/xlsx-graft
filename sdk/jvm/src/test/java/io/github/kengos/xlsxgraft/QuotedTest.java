// Quoted, how a message quotes text of the caller: on one line, and cut.

package io.github.kengos.xlsxgraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Collections;
import java.util.Random;
import org.junit.jupiter.api.Test;

class QuotedTest {

  static String times(String text, int count) {
    return String.join("", Collections.nCopies(count, text));
  }

  @Test
  void eachRunOfHiddenCharactersIsOneSpace() {
    String[] hidden = {
      "\u001b",
      "\0",
      "\r\n\t",
      "\u0085",
      "\u202e",
      "\u200d",
      "\ue000",
      "\u0378",
      "\ud800",
      "\udc00",
      "\u2028",
      "\u2029",
      "\udb40\udc01",
      "\n\u202e\ue000\ud800\u2028\u2029"
    };
    for (String run : hidden) {
      assertEquals("a b", Quoted.of("a" + run + "b"));
    }
    assertEquals(" a ", Quoted.of("\na\n"));
  }

  @Test
  void aTextOfAtMost200CharactersWithNoneHiddenIsItself() {
    String[] texts = {
      "",
      "  a  b ",
      "\u00a0a\u3000",
      "表 é e\u0301 😀 'a' \"b\" ~1/0",
      times("x", 200),
      times("😀", 200)
    };
    for (String text : texts) {
      assertEquals(text, Quoted.of(text));
    }
  }

  @Test
  void aLongerTextIsCutAfter200CodePoints() {
    String x199 = times("x", 199);
    assertEquals(times("x", 200) + "...", Quoted.of(times("x", 201)));
    assertEquals(times("表", 200) + "...", Quoted.of(times("表", 1000)));
    assertEquals(x199 + "😀...", Quoted.of(x199 + "😀y"));
    assertEquals(times("😀", 200) + "...", Quoted.of(times("😀", 201)));
    assertEquals(x199 + "e...", Quoted.of(x199 + "e\u0301"));
    assertEquals(" " + x199 + "...", Quoted.of(" " + x199 + " "));
    assertEquals(x199 + " ...", Quoted.of(x199 + "\n\ny"));
    assertEquals(x199 + " ", Quoted.of(x199 + "\n\n"));
  }

  @Test
  void theCharactersAreCountedAfterTheRunsBecomeSpaces() {
    assertEquals("a b", Quoted.of("a" + times("\n", 300) + "b"));
    assertEquals(times("a ", 100) + "...", Quoted.of(times("a\r\n", 150)));
  }

  @Test
  void anyTextIsOneLineOfAtMost203CharactersAndAShortPlainOneIsItself() {
    String[] plain = {"a", " ", "表", "é", "😀", "."};
    String[] hidden = {"\n", "\r", "\0", "\u001b", "\u202e", "\u2028", "\ud800", "\udc00"};
    Random random = new Random(404);
    for (int i = 0; i < 1000; i++) {
      StringBuilder given = new StringBuilder();
      StringBuilder text = new StringBuilder();
      int length = random.nextInt(500);
      for (int at = 0; at < length; at++) {
        given.append(plain[random.nextInt(plain.length)]);
        text.append(
            random.nextBoolean()
                ? plain[random.nextInt(plain.length)]
                : hidden[random.nextInt(hidden.length)]);
      }

      String out = Quoted.of(text.toString());
      assertTrue(out.codePointCount(0, out.length()) <= 203, out);
      assertTrue(out.codePoints().noneMatch(QuotedTest::isHidden), out);

      String short200 = given.toString();
      if (short200.codePointCount(0, short200.length()) > 200) {
        short200 = short200.substring(0, short200.offsetByCodePoints(0, 200)) + "...";
      }
      assertEquals(short200, Quoted.of(given.toString()));
    }
  }

  // A control character, a surrogate on its own, U+202E or a line separator: what the alphabet
  // above can leave in a text.
  private static boolean isHidden(int point) {
    return Character.isISOControl(point)
        || point >= 0xd800 && point <= 0xdfff
        || point == 0x202e
        || point == 0x2028;
  }
}
