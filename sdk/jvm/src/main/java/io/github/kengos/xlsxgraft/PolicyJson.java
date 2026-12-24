// The host's policy as the JSON the engine checked, for Verifier and Writer.

package io.github.kengos.xlsxgraft;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

final class PolicyJson {

  private PolicyJson() {}

  /**
   * The JSON of {@code policy} when the engine takes it, or {@code "null"} (the engine's defaults)
   * for a null policy, which {@code call} is not asked about.
   *
   * @throws PolicyInvalidException the engine does not take the policy
   * @throws IllegalArgumentException the policy holds a value JSON cannot write
   */
  static String checked(VerifyCall call, Map<String, ?> policy) {
    if (policy == null) {
      return "null";
    }
    String json = JsonWriter.write(policy);
    Capi.Lent lent = call.policy(utf8(json));
    Result<Void> result = VerifyReport.call(lent.status, lent.bytes);
    if (result.failed()) {
      List<Diagnostic> faults = new ArrayList<>();
      if (result.error() != null) {
        faults.add(result.error());
      }
      faults.addAll(result.diagnostics());
      throw new PolicyInvalidException(faults);
    }
    return json;
  }

  /**
   * The UTF-8 bytes of {@code json}, a policy or options the package wrote.
   *
   * @throws IllegalArgumentException the text cannot be encoded as UTF-8
   */
  static byte[] utf8(String json) {
    byte[] bytes = Capi.utf8(json);
    if (bytes == null) {
      throw new IllegalArgumentException(
          "the policy or a rule holds text that cannot be encoded as UTF-8 (an unpaired surrogate)");
    }
    return bytes;
  }
}
