/**
 * The rules of a call, the check of their keys, and the JSON the engine takes
 * them in, which checks their values.
 */

import * as opJson from './opJson.js';
import * as optionKeys from './optionKeys.js';

/**
 * The rules of one call, each optional; `null` is the same as left out.
 * `Verifier` and `Writer` throw a TypeError for a key that is not a property of
 * this interface, a TypeError or a RangeError for a value JSON does not have (a
 * function, a `Set`, NaN), and a RangeError for rules nested more than 100
 * objects and arrays deep. They do not throw for any other value the engine does
 * not accept (a target it cannot parse, a `failOn` it does not know): the engine
 * reports it as a `rules_invalid` or `target_invalid` diagnostic and does not
 * open the workbook.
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
 * Each rule, in the order the JSON writes them: for the value of the rule, its
 * function returns the key and value the JSON holds. A rule of
 * {@link VerifyRules} missing from this table fails the type check.
 */
const WRITTEN: Readonly<Record<keyof VerifyRules, (value: unknown) => [string, unknown]>> = {
  targets: (value) => ['targets', value],
  bestEffort: (value) => ['bestEffort', value],
  allowFunctions: (allow) => ['functions', { allow }],
  allowParts: (allow) => ['parts', { allow }],
  failOn: (value) => ['failOn', value],
};

/** The keys of {@link VerifyRules}. */
export const KEYS: readonly string[] = Object.keys(WRITTEN);

/**
 * Throws a TypeError for `rules` that are not a plain object, and for a key
 * that is not a rule. This function does not read the value of a rule:
 * {@link json} does.
 */
export function check(rules: unknown): void {
  optionKeys.check(rules, KEYS, 'rules');
}

/**
 * The JSON of `rules` by the engine's names, a rule that is `null` or left out
 * not written (`{}` when no rule is given). Each rule is read once, by its name.
 * A lone surrogate in a string is written as U+FFFD. The caller passes `rules`
 * to {@link check} first: this function does not throw for a key that is not a
 * rule, and leaves it out.
 *
 * Throws as {@link opJson.checked} does. Any other value is left for the engine
 * to check.
 */
export function json(rules: VerifyRules): string {
  const given = Object.fromEntries(KEYS.map((rule) => [rule, rules[rule as keyof VerifyRules]]));
  const read = opJson.checked(given, '/rules') as Readonly<Record<string, unknown>>;
  const written = Object.entries(WRITTEN).flatMap(([rule, write]) =>
    read[rule] == null ? [] : [write(read[rule])],
  );
  return JSON.stringify(Object.fromEntries(written));
}
