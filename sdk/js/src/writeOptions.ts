/** The options of the entries of a `Writer`. */

import * as optionKeys from './optionKeys.js';
import type { VerifyRules } from './verifyRules.js';
import * as verifyRules from './verifyRules.js';

/**
 * The options of a call that opens a workbook; `null` is the same as left out,
 * except for `timezone`, where it throws a RangeError.
 */
export interface WriteOpenOptions {
  /** The workbook's modified date, written in UTC to the second. */
  modified?: Date | null | undefined;
  /**
   * The zone of the `Date` values of cells, UTC unless given: any zone
   * `Intl.DateTimeFormat` takes. A `Date` is written as the wall-clock time in
   * it. It does not change `created` or `modified`.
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

const OPEN_KEYS = ['modified', 'timezone', 'rules'] as const;
const CREATE_KEYS = [...OPEN_KEYS, 'default', 'created'] as const;

/**
 * The options of a call that creates a workbook, in an object of this package:
 * each option of `options` is read once, here. The values are not checked,
 * except for the keys of `rules`.
 *
 * Throws a TypeError for options that are not a plain object, for a key that is
 * not an option of a call that creates a workbook, for `rules` that are not a
 * plain object, and for a key of `rules` that is not a rule.
 */
export function readCreate(options: WriteCreateOptions): WriteCreateOptions {
  return read(options, CREATE_KEYS, ruleHint);
}

/** As {@link readCreate}, for a call that opens a workbook. */
export function readOpen(options: WriteOpenOptions): WriteOpenOptions {
  return read(options, OPEN_KEYS, (key) =>
    key === 'created' || key === 'default'
      ? `: \`open\` takes no \`${key}\`, an opened workbook keeps its own`
      : ruleHint(key),
  );
}

function read(
  options: WriteCreateOptions,
  keys: readonly (keyof WriteCreateOptions)[],
  hint: (key: string) => string,
): WriteCreateOptions {
  optionKeys.check(options, keys, 'options', hint);
  const given = Object.fromEntries(keys.map((key) => [key, options[key]])) as WriteCreateOptions;
  if (given.rules !== null && given.rules !== undefined) {
    verifyRules.check(given.rules);
  }
  return given;
}

function ruleHint(key: string): string {
  return verifyRules.KEYS.includes(key) ? ': write it under `rules`' : '';
}
