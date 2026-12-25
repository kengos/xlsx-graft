/**
 * The line of a `rows`, `appendRows` or `replaceRows` op, which holds all rows
 * of one call of a row method. Not exported from the package.
 */

import * as opJson from './opJson.js';
import * as opLine from './opLine.js';
import * as optionKeys from './optionKeys.js';
import * as rowJson from './rowJson.js';
import type { Zone } from './zone.js';

/**
 * The line of the op `op` on `sheet` up to its rows: the object with the keys
 * `op`, `sheet` and, when `options` gives it, `columns`, without its closing
 * brace. Throws as {@link optionKeys.read} and {@link opLine.text} do.
 */
export function head(op: string, sheet: unknown, options: unknown): string {
  return opLine.text(op, { sheet }, optionKeys.read(options, ['columns'])).slice(0, -1);
}

/**
 * Checks that `rows` is what a row method takes: an iterable that is not a
 * string, or `null`. A value with both iterators is read as a synchronous one.
 * Nothing of `rows` is read.
 *
 * Throws a TypeError otherwise; for an async iterable its message ends in
 * `asyncRows`.
 */
export function checkRows(
  rows: unknown,
  asyncRows: string,
): asserts rows is Iterable<unknown> | null {
  if (rows === null) {
    return;
  }
  // A string is iterable, but its characters are no rows, and an empty one
  // would be read as no row.
  if (typeof rows !== 'string') {
    const iterable = rows as Partial<Iterable<unknown> & AsyncIterable<unknown>> | undefined;
    if (typeof iterable?.[Symbol.iterator] === 'function') {
      return;
    }
    if (typeof iterable?.[Symbol.asyncIterator] === 'function') {
      throw new TypeError(`\`rows\` is an async iterable, ${asyncRows}`);
    }
  }
  throw new TypeError(
    `\`rows\` is ${opJson.kind(rows)}, which is no iterable of rows: give an array of rows, ` +
      '[] for none',
  );
}

/**
 * The whole line: `head` and the rows, each read and written in turn, or
 * `null` for `rows` that are `null`. Throws as {@link rowJson.text} does, and
 * what reading `rows` throws; the iterator is closed then.
 */
export function line(head: string, rows: Iterable<unknown> | null, zone: Zone): string {
  if (rows === null) {
    return `${head},"rows":null}`;
  }
  const written: string[] = [];
  for (const row of rows) {
    written.push(rowJson.text(row, written.length, zone));
  }
  return `${head},"rows":[${written.join(',')}]}`;
}
