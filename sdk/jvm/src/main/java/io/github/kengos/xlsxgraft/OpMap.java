// The members of one op that an op method writes, in the order they are put: "op" first.

package io.github.kengos.xlsxgraft;

import java.util.Collections;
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

  /**
   * A new map that cannot be changed, of the members of {@code members} with {@code key} set to
   * {@code value}, or without {@code key} when {@code value} is null: the step each method of an
   * options class takes.
   */
  static Map<String, Object> with(Map<String, Object> members, String key, Object value) {
    Map<String, Object> copy = new LinkedHashMap<>(members);
    if (value == null) {
      copy.remove(key);
    } else {
      copy.put(key, value);
    }
    return Collections.unmodifiableMap(copy);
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
