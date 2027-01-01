package io.github.kengos.xlsxgraft;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Where the link that {@link WriteSession#hyperlink(String, String, HyperlinkOptions)} adds goes,
 * and its tooltip. Give one of {@link #url url}, {@link #target(String) target} and {@link
 * #definedName definedName}; the engine refuses none and more than one. A value of this class does
 * not change: each method returns a new one. A null argument leaves the method's key out of the op,
 * also when an earlier call of the same method gave a value; an argument that is not null replaces
 * the earlier value.
 *
 * <p>The SDK does not check the content of a value: the engine ends the session at a value it does
 * not take.
 *
 * <pre>{@code
 * session.hyperlink("Data", "A1", HyperlinkOptions.none().url("https://example.com/"));
 * session.hyperlink("Data", "A2", HyperlinkOptions.none().target("My Data", "B2"));
 * }</pre>
 */
public final class HyperlinkOptions {

  private static final HyperlinkOptions NONE =
      new HyperlinkOptions(Collections.<String, Object>emptyMap());

  // The keys of the hyperlink op that were given, in the order given.
  final Map<String, Object> members;

  private HyperlinkOptions(Map<String, Object> members) {
    this.members = members;
  }

  /**
   * The options with nothing given.
   *
   * @return options with no destination and no tooltip
   */
  public static HyperlinkOptions none() {
    return NONE;
  }

  /**
   * These options with an address as the destination.
   *
   * @param url an {@code http://}, {@code https://} or {@code mailto:} address; null to leave the
   *     key out
   * @return the new options
   */
  public HyperlinkOptions url(String url) {
    return with("url", url);
  }

  /**
   * These options with a sheet of the workbook as the destination, at its cell {@code A1}.
   *
   * @param sheet the sheet's name; null to leave the key {@code target} out
   * @return the new options
   */
  public HyperlinkOptions target(String sheet) {
    return target(sheet, null);
  }

  /**
   * These options with cells of the workbook as the destination.
   *
   * <p>With a {@code range} and a null {@code sheet}, the sheet is sent as {@code null}, which the
   * engine refuses.
   *
   * @param sheet the sheet's name
   * @param range a cell or a range of the sheet; null to leave the range out. When both arguments
   *     are null, the key {@code target} is left out
   * @return the new options
   */
  public HyperlinkOptions target(String sheet, String range) {
    if (sheet == null && range == null) {
      return with("target", null);
    }
    Map<String, Object> target = new LinkedHashMap<>();
    target.put("sheet", sheet);
    if (range != null) {
      target.put("range", range);
    }
    return with("target", Collections.unmodifiableMap(target));
  }

  /**
   * These options with a defined name as the destination.
   *
   * @param definedName a defined name of the workbook or of the link's sheet; null to leave the key
   *     out
   * @return the new options
   */
  public HyperlinkOptions definedName(String definedName) {
    return with("definedName", definedName);
  }

  /**
   * These options with what is shown when the pointer is over the link.
   *
   * @param tooltip the text; null to leave the key out
   * @return the new options
   */
  public HyperlinkOptions tooltip(String tooltip) {
    return with("tooltip", tooltip);
  }

  private HyperlinkOptions with(String key, Object value) {
    Map<String, Object> copy = new LinkedHashMap<>(members);
    if (value == null) {
      copy.remove(key);
    } else {
      copy.put(key, value);
    }
    return new HyperlinkOptions(Collections.unmodifiableMap(copy));
  }
}
