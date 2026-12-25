// The lines the SDK itself writes in a write session: the create or open line that starts it and
// the save line that ends it.

package io.github.kengos.xlsxgraft;

import java.time.Instant;
import java.util.LinkedHashMap;
import java.util.Map;

final class SessionLines {

  private SessionLines() {}

  /**
   * The {@code create} line; {@code default} and {@code rules} are left out when nothing is in
   * them.
   */
  static byte[] create(WriteCreateOptions options) {
    Map<String, Object> line = op("create");
    Map<String, Object> defaults = new LinkedHashMap<>();
    put(defaults, "font", options.font);
    put(defaults, "rowHeight", options.rowHeight);
    if (!defaults.isEmpty()) {
      line.put("default", defaults);
    }
    rules(line, options.rules);
    return OpJson.line(line);
  }

  /** The {@code open} line; {@code rules} is left out when no rule is given. */
  static byte[] open(WriteOpenOptions options) {
    Map<String, Object> line = op("open");
    rules(line, options.rules);
    return OpJson.line(line);
  }

  /** The {@code save} line, with no {@code properties} when neither date is given. */
  static byte[] save(Instant created, Instant modified) {
    Map<String, Object> line = op("save");
    Map<String, Object> properties = new LinkedHashMap<>();
    put(properties, "created", created == null ? null : WriteDates.text(created));
    put(properties, "modified", modified == null ? null : WriteDates.text(modified));
    if (!properties.isEmpty()) {
      line.put("properties", properties);
    }
    return OpJson.line(line);
  }

  private static Map<String, Object> op(String name) {
    Map<String, Object> line = new LinkedHashMap<>();
    line.put("op", name);
    return line;
  }

  private static void rules(Map<String, Object> line, VerifyRules rules) {
    Map<String, Object> given = rules == null ? null : rules.json();
    if (given != null && !given.isEmpty()) {
      line.put("rules", given);
    }
  }

  private static void put(Map<String, Object> map, String key, Object value) {
    if (value != null) {
      map.put(key, value);
    }
  }
}
