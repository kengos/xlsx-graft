// The members of an options object, which does not change: the step each of its methods takes.

package io.github.kengos.xlsxgraft;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

final class OptionMembers {

  private OptionMembers() {}

  /**
   * A new map that cannot be changed, of the members of {@code members} with {@code key} set to
   * {@code value}, or without {@code key} when {@code value} is null.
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
}
