/**
 * The request of `describeSheet`, the check of its keys, and the options JSON of
 * a view call written from it, `{"sheet", "sheetIndex", "range", "maxRows",
 * "maxColumns"}`.
 */

import * as opJson from './opJson.js';
import * as optionKeys from './optionKeys.js';
import { MAX_OPTIONS_BYTES } from './optionsLimit.js';

/**
 * Which sheet of a workbook `describeSheet` shows and how much of it, each key
 * optional; `null` is the same as left out. The call throws a TypeError for a
 * request that is not a plain object, for a key that is not a property of this
 * interface and for a value that is not a string, a number or a boolean, and a
 * RangeError for NaN, an infinity and a string with a lone surrogate. The engine
 * checks any other value: for one it refuses, the call throws a RangeError with
 * the engine's message.
 */
export interface SheetRequest {
  /** The sheet's name, or its index from 0 when a number; the first sheet when left out. */
  sheet?: string | number | null;
  /** The range to show, in A1 form (`"A1:H50"`): the cells shown start at its top left cell and never go past it. Left out, the cells shown start at A1 and run to `maxRows` rows and `maxColumns` columns. */
  range?: string | null;
  /** The most rows to show, 1 to 10000; 100 when left out. */
  maxRows?: number | null;
  /** The most columns to show, 1 to 1000; 30 when left out. */
  maxColumns?: number | null;
}

/**
 * Each key, in the order the JSON writes them, and what it takes, as the message
 * of an error says it. A key of {@link SheetRequest} missing from this table
 * fails the type check.
 */
const TAKES: Readonly<Record<keyof SheetRequest, string>> = {
  sheet: 'a string or a number',
  range: 'a string',
  maxRows: 'a number',
  maxColumns: 'a number',
};

/** The keys of {@link SheetRequest}. */
const KEYS = Object.keys(TAKES) as readonly (keyof SheetRequest)[];

// Throws a TypeError for a `value` that is not a string, a number or a boolean,
// and a RangeError for NaN, an infinity and a string with a lone surrogate.
function check(key: keyof SheetRequest, value: unknown): void {
  if (!['string', 'number', 'boolean'].includes(typeof value)) {
    throw new TypeError(`\`${key}\` is ${opJson.kind(value)}, not ${TAKES[key]}`);
  }
  opJson.check(value, `/request/${key}`);
}

/**
 * The options JSON of `request`: the keys that have a value, `sheet` as
 * `sheetIndex` when it is a number. Each value is read once. A string, a finite
 * number or a boolean is left for the engine to check, whichever the key takes.
 *
 * Throws a TypeError for a `request` that is not a plain object, for a key that
 * a request does not have and for a value of any other type, and a RangeError
 * for NaN, an infinity, a string with a lone surrogate (written as U+FFFD it
 * would name another sheet or range) and options of more than 2 MiB.
 */
export function build(request: SheetRequest): string {
  const written: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(optionKeys.given(request, KEYS, 'request'))) {
    check(key as keyof SheetRequest, value);
    written[key === 'sheet' && typeof value === 'number' ? 'sheetIndex' : key] = value;
  }
  const options = JSON.stringify(written);
  const size = Buffer.byteLength(options);
  if (size > MAX_OPTIONS_BYTES) {
    throw new RangeError(
      `the options are ${size} bytes of JSON; the engine takes ${MAX_OPTIONS_BYTES}`,
    );
  }
  return options;
}
