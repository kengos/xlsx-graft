/**
 * The check that the host's policy is a plain object, and the policy as JSON,
 * checked by the engine. Not exported from the package.
 */

import type { Addon } from './addon.js';
import { PolicyInvalidError } from './errors.js';
import * as opJson from './opJson.js';
import * as verifyReport from './verifyReport.js';
import * as wellFormedJson from './wellFormedJson.js';

/**
 * Throws a TypeError for a `policy` that is not a plain object; `null` and
 * `undefined` are no policy. An instance of a class, such as a `Map`, can be
 * written as `{}`, which the engine takes as its defaults. This function does
 * not look at the keys and the values of the policy: the engine checks those
 * that the JSON of the policy holds.
 */
export function check(policy: unknown): void {
  if (policy !== null && policy !== undefined && !opJson.isPlainObject(policy)) {
    throw new TypeError(`\`policy\` is ${opJson.kind(policy)}, not a plain object`);
  }
}

/**
 * The JSON of `policy` when the engine accepts it, and the string `null` when
 * no policy is given (`null` or `undefined`). The caller passes `policy` to
 * {@link check} first.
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
