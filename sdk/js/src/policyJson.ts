/**
 * The host's policy as JSON: the check of its values, which needs no addon, and
 * the engine's check of the JSON. Not exported from the package.
 */

import type { Addon } from './addon.js';
import { PolicyInvalidError } from './errors.js';
import * as opJson from './opJson.js';
import * as verifyReport from './verifyReport.js';

/**
 * The JSON of `policy`, and the string `null` when no policy is given (`null`
 * or `undefined`). The policy is read once. A key whose value is `undefined` is
 * left out, and a lone surrogate in a string (a key too) is written as U+FFFD.
 * The keys, and the values JSON has, are left for the engine to check.
 *
 * Throws a TypeError for a `policy` that is not a plain object, and as
 * {@link opJson.checked} does for a value in it that JSON does not have.
 */
export function json(policy: unknown): string {
  if (policy === null || policy === undefined) {
    return 'null';
  }
  if (!opJson.isPlainObject(policy)) {
    throw new TypeError(`\`policy\` is ${opJson.kind(policy)}, not a plain object`);
  }
  return JSON.stringify(opJson.checked(policy, '/policy'));
}

/**
 * `policy`, the JSON {@link json} returned, when the engine accepts it. The
 * engine is not asked about the string `null`, which is no policy.
 *
 * Throws a {@link PolicyInvalidError} when the engine does not take the policy.
 */
export function checked(addon: Addon, policy: string): string {
  if (policy === 'null') {
    return policy;
  }
  const result = verifyReport.call(addon.checkPolicy(policy));
  if (result.failed) {
    throw new PolicyInvalidError([...(result.error ? [result.error] : []), ...result.diagnostics]);
  }
  return policy;
}
