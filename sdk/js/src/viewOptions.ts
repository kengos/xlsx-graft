/**
 * The request of `describeSheet`, the check of its keys, and the options JSON of
 * a view call written from it, `{"sheet", "sheetIndex", "range", "maxRows",
 * "maxColumns"}`.
 */

import * as optionKeys from './optionKeys.js';
import { MAX_OPTIONS_BYTES } from './optionsLimit.js';

/**
 * Which sheet of a workbook `describeSheet` shows and how much of it, each key
 * optional; `null` is the same as left out. The call throws a TypeError for a
 * request that is not a plain object and for a key that is not a property of
 * this interface. The engine checks the values: for one it refuses, the call
 * throws a RangeError with the engine's message.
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
 * Each key, in the order the JSON writes them: for the value of the key, its
 * function returns the key and value the JSON holds. A key of
 * {@link SheetRequest} missing from this table fails the type check.
 */
const WRITTEN: Readonly<Record<keyof SheetRequest, (value: unknown) => [string, unknown]>> = {
  sheet: (value) => [
    typeof value === 'number' ? 'sheetIndex' : 'sheet',
    refuseLoneSurrogate(value),
  ],
  range: (value) => ['range', refuseLoneSurrogate(value)],
  maxRows: (value) => ['maxRows', value],
  maxColumns: (value) => ['maxColumns', value],
};

/** The keys of {@link SheetRequest}. */
const KEYS = Object.keys(WRITTEN) as readonly (keyof SheetRequest)[];

// `value` as it is. Throws a RangeError for a string that holds a lone surrogate.
function refuseLoneSurrogate(value: unknown): unknown {
  if (typeof value === 'string' && !value.isWellFormed()) {
    throw new RangeError(
      'the sheet or the range holds a lone surrogate, which cannot be written as UTF-8',
    );
  }
  return value;
}

/**
 * The options JSON of `request`: the keys that have a value, `sheet` as
 * `sheetIndex` when it is a number. The values are not checked: the engine
 * refuses a wrong one.
 *
 * Throws a RangeError for a `sheet` or a `range` that holds a lone surrogate
 * (written as U+FFFD it would name another sheet or range) and for options of
 * more than 2 MiB, and a TypeError for a `request` that is not a plain object,
 * for a key that a request does not have and for a value JSON cannot write.
 */
export function build(request: SheetRequest): string {
  optionKeys.check(request, KEYS, 'request');
  // Every value is read before any of them is looked at for a lone surrogate.
  const read = Object.entries(WRITTEN).map(
    ([key, written]) => [written, request[key as keyof SheetRequest]] as const,
  );
  const given = read.flatMap(([written, value]) => (value == null ? [] : [written(value)]));
  const options = JSON.stringify(Object.fromEntries(given));
  const size = Buffer.byteLength(options);
  if (size > MAX_OPTIONS_BYTES) {
    throw new RangeError(
      `the options are ${size} bytes of JSON; the engine takes ${MAX_OPTIONS_BYTES}`,
    );
  }
  return options;
}
