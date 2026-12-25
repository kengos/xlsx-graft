/** The options of the entries of a `Writer`. */

import * as optionKeys from './optionKeys.js';
import type { VerifyRules } from './verifyRules.js';

/**
 * The options of a call that opens a workbook; `null` is the same as left out,
 * except for `timezone`, where it throws a RangeError.
 */
export interface WriteOpenOptions {
  /** The workbook's modified date, written in UTC to the second. */
  modified?: Date | null | undefined;
  /**
   * The zone of the caller's `Date` values, UTC unless given: any zone
   * `Intl.DateTimeFormat` takes. It does not change `created` or `modified`.
   * In this version it is only checked: no op method takes a `Date` yet.
   */
  timezone?: string | undefined;
  /** The rules the workbook written is verified with, as `Verifier.verify` takes them. */
  rules?: VerifyRules | null | undefined;
}

/**
 * The options of a call that creates a workbook; `null` is the same as left
 * out, except for `timezone`, where it throws a RangeError.
 */
export interface WriteCreateOptions extends WriteOpenOptions {
  /**
   * The `default` of the `create` op: the font and the row height of the
   * workbook. No key is renamed and no value is changed.
   */
  default?:
    | {
        font?: { name: string; size: number } | undefined;
        rowHeight?: number | undefined;
      }
    | null
    | undefined;
  /** The workbook's created date, written in UTC to the second. */
  created?: Date | null | undefined;
}

const RULE_KEYS = ['targets', 'bestEffort', 'allowFunctions', 'allowParts', 'failOn'];
const OPEN_KEYS = ['modified', 'timezone', 'rules'];
const CREATE_KEYS = [...OPEN_KEYS, 'default', 'created'];

/**
 * Throws a TypeError for options that are not an object, for a key that is not
 * an option of a call that creates a workbook, for `rules` that are not an
 * object, and for a key of `rules` that is not a rule.
 */
export function checkCreate(options: WriteCreateOptions): void {
  check(options, CREATE_KEYS, ruleHint);
}

/** As {@link checkCreate}, for a call that opens a workbook. */
export function checkOpen(options: WriteOpenOptions): void {
  check(options, OPEN_KEYS, (key) =>
    key === 'created' || key === 'default'
      ? `: \`open\` takes no \`${key}\`, an opened workbook keeps its own`
      : ruleHint(key),
  );
}

function check(
  options: WriteOpenOptions,
  keys: readonly string[],
  hint: (key: string) => string,
): void {
  optionKeys.check(options, keys, 'options', hint);
  if (options.rules !== null && options.rules !== undefined) {
    optionKeys.check(options.rules, RULE_KEYS, 'rules');
  }
}

function ruleHint(key: string): string {
  return RULE_KEYS.includes(key) ? ': write it under `rules`' : '';
}
