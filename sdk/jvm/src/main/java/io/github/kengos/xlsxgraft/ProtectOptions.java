package io.github.kengos.xlsxgraft;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * The optional keys of the protection that {@link WriteSession#protectSheet(String,
 * ProtectOptions)} gives a sheet. A value of this class does not change: each method returns a new
 * one. A null argument leaves the method's key out of the op, also when an earlier call of the same
 * method gave a value; an argument that is not null replaces the earlier value.
 *
 * <p>The SDK does not check the content of a value: the engine ends the session at a value it does
 * not take.
 *
 * <pre>{@code
 * ProtectOptions options =
 *     ProtectOptions.none()
 *         .password("secret")
 *         .allow(Collections.singletonMap("formatCells", true));
 * session.protectSheet("Data", options);
 * }</pre>
 */
public final class ProtectOptions {

  private static final ProtectOptions NONE =
      new ProtectOptions(Collections.<String, Object>emptyMap());

  // The keys of the protectSheet op that were given, in the order given.
  final Map<String, Object> members;

  private ProtectOptions(Map<String, Object> members) {
    this.members = members;
  }

  /**
   * The options with nothing given.
   *
   * @return options that protect a sheet without a password and allow what the engine allows when
   *     the op has no {@code allow}
   */
  public static ProtectOptions none() {
    return NONE;
  }

  /**
   * These options with a password, whose hash the workbook stores.
   *
   * @param password the password, 1 to 255 UTF-16 code units; null to leave the key out
   * @return the new options
   */
  public ProtectOptions password(String password) {
    return with("password", password);
  }

  /**
   * These options with the salt of the password's hash. The engine refuses a salt given without a
   * password.
   *
   * @param salt 16 bytes in base64 with the padding {@code ==}; null to leave the key out, and the
   *     engine then takes 16 random bytes
   * @return the new options
   */
  public ProtectOptions salt(String salt) {
    return with("salt", salt);
  }

  /**
   * These options with the spin count of the password's hash. The engine refuses a spin count given
   * without a password.
   *
   * @param spinCount from 1 to 10,000,000; null to leave the key out, and the engine then takes
   *     100,000
   * @return the new options
   */
  public ProtectOptions spinCount(Integer spinCount) {
    return with("spinCount", spinCount);
  }

  /**
   * These options with what the protected sheet allows.
   *
   * <p>The keys may be snake_case or camelCase and are sent in camelCase. The map is copied when
   * this method is called.
   *
   * @param allow booleans under keys such as {@code formatCells}, {@code sort} and {@code
   *     autoFilter}; null to leave the key out
   * @return the new options
   * @throws IllegalArgumentException the map holds NaN, an infinity, or a value of a type other
   *     than String, Boolean, Byte, Short, Integer, Long, Float, Double, Map and List (null is
   *     taken)
   */
  public ProtectOptions allow(Map<String, ?> allow) {
    return with("allow", allow == null ? null : OpValues.map(allow, Place.of("allow")));
  }

  private ProtectOptions with(String key, Object value) {
    Map<String, Object> copy = new LinkedHashMap<>(members);
    if (value == null) {
      copy.remove(key);
    } else {
      copy.put(key, value);
    }
    return new ProtectOptions(Collections.unmodifiableMap(copy));
  }
}
