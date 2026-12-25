/** The rules of a call, and the JSON the engine takes them in. */

import * as wellFormedJson from './wellFormedJson.js';

/**
 * The rules of one call, each optional; `null` is the same as left out. A
 * wrong value is not thrown for: the engine reports it as a `rules_invalid`
 * or `target_invalid` diagnostic and does not open the workbook.
 */
export interface VerifyRules {
  /** The versions the workbook must run in (`"excel >= 2016"`); a problem with one is an error. */
  targets?: readonly string[] | null;
  /** The versions the workbook should run in; a problem with one is a warning. */
  bestEffort?: readonly string[] | null;
  /** Functions the engine refuses by default that are allowed, named without an `_xlfn.` prefix. */
  allowFunctions?: readonly string[] | null;
  /**
   * Kinds of part the engine refuses by default that are allowed (`macro`,
   * `external_link`, `dde`, `ole`, `activex`, `data_connection`,
   * `web_publish`).
   */
  allowParts?: readonly string[] | null;
  /**
   * `"warn"` to fail on a warning too; the stricter of this and the policy's
   * `failOn` counts.
   */
  failOn?: string | null;
}

/**
 * The JSON of `rules` by the engine's names, a rule that is `null` or left out
 * not written (`{}` when no rule is given). A lone surrogate in a string is
 * written as U+FFFD. A key that is not a rule is not written.
 *
 * Throws a TypeError for a rule JSON cannot write.
 */
export function json(rules: VerifyRules): string {
  const { targets, bestEffort, allowFunctions, allowParts, failOn } = rules;
  const wanted = {
    targets,
    bestEffort,
    functions: allowFunctions == null ? null : { allow: allowFunctions },
    parts: allowParts == null ? null : { allow: allowParts },
    failOn,
  };
  const given = Object.fromEntries(Object.entries(wanted).filter(([, value]) => value != null));
  return wellFormedJson.call(given);
}
