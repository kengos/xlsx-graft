/**
 * The JSON of one row of a `rows`, `appendRows` or `replaceRows` op. Not
 * exported from the package.
 */

import * as cellJson from './cellJson.js';
import * as opJson from './opJson.js';
import { Row } from './values.js';
import type { Zone } from './zone.js';

/**
 * `row`, an array of cells or an object with `cells`, as JSON. `index` is
 * where the row is in the rows the caller gave, from 0, and the messages of
 * the errors name it. A `Date` is written as the wall-clock time in `zone`.
 *
 * The keys of a row object are written in their order, unchanged, except that
 * a `row` and a `height` that are `undefined` are left out. Throws a TypeError
 * for what is no row and for `cells` that are not an array or `null`, and as
 * {@link cellJson.of} does for a cell.
 */
export function text(row: unknown, index: number, zone: Zone): string {
  const pointer = `/rows/${index}`;
  if (Array.isArray(row)) {
    return JSON.stringify({ cells: cells(row, pointer, zone) });
  }
  if (!opJson.isPlainObject(row)) {
    const hint = row instanceof Row ? '; give `row.values`' : '';
    throw new TypeError(
      `${opJson.at(pointer)} is ${opJson.kind(row)}, which is no row: a row is an array of ` +
        `cells, or an object with cells, row and height${hint}`,
    );
  }
  const read = opJson.shallowCopy(row, pointer);
  const given = read.cells;
  if (given !== null && !Array.isArray(given)) {
    throw new TypeError(
      `${opJson.at(`${pointer}/cells`)} is ${opJson.kind(given)}, but the cells of a row are ` +
        'an array, [] for a row with no cell',
    );
  }
  const omitted = ['row', 'height'];
  const copy = opJson.copy({ ...read, cells: null }, pointer, omitted) as Record<string, unknown>;
  copy.cells = given === null ? null : cells(given, pointer, zone);
  return JSON.stringify(copy);
}

function cells(values: readonly unknown[], pointer: string, zone: Zone): unknown[] {
  const parent = `${pointer}/cells`;
  const written: unknown[] = [];
  // By index, so a hole of the array is seen as `undefined`.
  for (let column = 0; column < values.length; column++) {
    written.push(cellJson.of(values[column], parent, column, zone));
  }
  return written;
}
