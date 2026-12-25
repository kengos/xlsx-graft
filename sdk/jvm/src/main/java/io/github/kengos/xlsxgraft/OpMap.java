// The members of one op that an op method writes, in the order they are put: "op" first.

package io.github.kengos.xlsxgraft;

import java.util.LinkedHashMap;
import java.util.Map;

final class OpMap {

  private final Map<String, Object> members = new LinkedHashMap<>();

  private OpMap() {}

  /** An op named {@code op}, with no other member yet. */
  static OpMap of(String op) {
    OpMap map = new OpMap();
    map.members.put("op", op);
    return map;
  }

  /** Puts a required key; a null value is sent as {@code null}. */
  OpMap required(String key, Object value) {
    members.put(key, value);
    return this;
  }

  /** Puts an optional key, or nothing when {@code value} is null. */
  OpMap optional(String key, Object value) {
    if (value != null) {
      members.put(key, value);
    }
    return this;
  }

  /**
   * Puts every member of {@code others}; a later call of {@link #required}, or of {@link #optional}
   * with a value that is not null, replaces the value {@code others} has for the same key.
   */
  OpMap all(Map<String, ?> others) {
    members.putAll(others);
    return this;
  }

  Map<String, Object> members() {
    return members;
  }
}
