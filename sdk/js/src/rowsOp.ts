/**
 * The arguments of a row method, and the parts of the line of a `rows`,
 * `appendRows` or `replaceRows` op. Not exported from the package.
 */

import * as opJson from './opJson.js';
import * as opLine from './opLine.js';
import * as optionKeys from './optionKeys.js';
import type { RowsLine } from './rowsOpLines.js';

/**
 * The line of the op `op` on `sheet` up to its rows: the object with the keys
 * `op`, `sheet` and, when `options` gives it, `columns`, without its closing
 * brace. Throws as {@link optionKeys.read} and {@link opLine.text} do.
 */
export function head(op: string, sheet: unknown, options: unknown): string {
  return opLine.text(op, { sheet }, optionKeys.read(options, ['columns'])).slice(0, -1);
}

/**
 * Whether `rows` is read as an async iterable: it has an async iterator and no
 * synchronous one.
 */
export function isAsync(rows: unknown): rows is AsyncIterable<unknown> {
  const iterable = rows as Partial<Iterable<unknown> & AsyncIterable<unknown>> | null | undefined;
  return (
    typeof iterable?.[Symbol.iterator] !== 'function' &&
    typeof iterable?.[Symbol.asyncIterator] === 'function'
  );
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
    const iterable = rows as Partial<Iterable<unknown>> | undefined;
    if (typeof iterable?.[Symbol.iterator] === 'function') {
      return;
    }
    if (isAsync(rows)) {
      throw new TypeError(`\`rows\` is an async iterable, ${asyncRows}`);
    }
  }
  throw new TypeError(
    `\`rows\` is ${opJson.kind(rows)}, which is no iterable of rows: give an array of rows, ` +
      '[] for none',
  );
}

/** The line of an op whose rows are `null`, which the engine refuses. */
export function nullRows(head: string): RowsLine {
  return { json: `${head},"rows":null}`, firstItem: 0 };
}
