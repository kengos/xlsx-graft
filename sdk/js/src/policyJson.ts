/** The host's policy as JSON, checked by the engine. Not exported from the package. */

import type { Addon } from './addon.js';
import { PolicyInvalidError } from './errors.js';
import * as verifyReport from './verifyReport.js';
import * as wellFormedJson from './wellFormedJson.js';

/**
 * The JSON of `policy` when the engine accepts it, and the string `null` when
 * no policy is given (`null` or `undefined`).
 *
 * Throws a {@link PolicyInvalidError} when the engine does not take the
 * policy, and a TypeError for a policy that holds a value JSON cannot write.
 */
export function checked(
  addon: Addon,
  policy: Readonly<Record<string, unknown>> | null | undefined,
): string {
  if (policy == null) {
    return 'null';
  }
  const json = wellFormedJson.call(policy);
  const result = verifyReport.call(addon.checkPolicy(json));
  if (result.failed) {
    throw new PolicyInvalidError([...(result.error ? [result.error] : []), ...result.diagnostics]);
  }
  return json;
}
