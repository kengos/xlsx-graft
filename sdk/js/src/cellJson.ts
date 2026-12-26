/**
 * The JSON value of one cell, as the reference page `rows-json` takes it. Not
 * exported from the package.
 */

import { types } from 'node:util';
import { CalendarDate, CellError, TimeOfDay } from './cellClasses.js';
import * as instant from './instant.js';
import * as opJson from './opJson.js';
import type { Zone } from './zone.js';

/** What the message of the error for a BigInt given as a value says to do. */
export const bigintHint = 'give Number(v), or Cell.string(String(v)) to keep its digits';

const TAKEN =
  'a cell takes null, a string, a boolean, a number, a Date, a CalendarDate, a TimeOfDay, ' +
  'a CellError or a tagged cell';

/**
 * The JSON value of the cell `value`: a plain value as it is, a tagged cell
 * for a `Date`, a {@link CalendarDate}, a {@link TimeOfDay} or a
 * {@link CellError}, and a copy of a tagged cell. A `Date` is written as the
 * wall-clock time in `zone`. `parent` and `key` make the JSON pointer of the
 * cell, which the message of an error names.
 *
 * Throws a TypeError for a value no cell takes, and a RangeError for NaN, an
 * infinity, a string with a lone surrogate, an invalid `Date` and a `Date`
 * whose year in `zone` is not from 0 to 9999.
 */
export function of(value: unknown, parent: string, key: string | number, zone: Zone): unknown {
  // Most cells are null, a boolean, a string or a number, which are returned
  // without building the pointer.
  if (
    value === null ||
    typeof value === 'boolean' ||
    (typeof value === 'string' && value.isWellFormed()) ||
    (typeof value === 'number' && Number.isFinite(value))
  ) {
    return value;
  }
  const pointer = `${parent}/${key}`;
  if (typeof value === 'string' || typeof value === 'number') {
    opJson.check(value, pointer);
  }
  if (value instanceof CalendarDate) {
    return { date: text(value, `${pointer}/date`) };
  }
  if (value instanceof TimeOfDay) {
    return { time: text(value, `${pointer}/time`) };
  }
  if (value instanceof CellError) {
    // A text that is undefined would be left out: `{}` is an empty cell.
    return { error: opJson.copy(value.text, `${pointer}/error`) };
  }
  if (types.isDate(value)) {
    return { datetime: datetime(instant.of(value), pointer, zone) };
  }
  if (opJson.isPlainObject(value)) {
    return tagged(value, pointer);
  }
  if (value === undefined) {
    throw new TypeError(`${opJson.at(pointer)} is undefined; an empty cell is null`);
  }
  if (typeof value === 'bigint') {
    throw new TypeError(`${opJson.at(pointer)} is a bigint; ${bigintHint}`);
  }
  throw new TypeError(
    `${opJson.at(pointer)} is ${opJson.kind(value)}, which is no cell value: ${TAKEN}`,
  );
}

/** Whether `value` is of a class that {@link of} writes as a tagged cell. */
export function isConverted(value: unknown): boolean {
  return (
    types.isDate(value) ||
    value instanceof CalendarDate ||
    value instanceof TimeOfDay ||
    value instanceof CellError
  );
}

// The text of `value`, read once and checked as any string of an op is.
function text(value: CalendarDate | TimeOfDay, pointer: string): string {
  const read = String(value);
  if (!read.isWellFormed()) {
    opJson.check(read, pointer);
  }
  return read;
}

// The wall-clock time in `zone` at the time value `at`.
function datetime(at: number, pointer: string, zone: Zone): string {
  if (Number.isNaN(at)) {
    throw new RangeError(`${opJson.at(pointer)} is an invalid Date`);
  }
  const [year, month, day, hour, minute, second, ms] = zone.wall(at) as number[];
  if (!(year >= 0 && year <= 9999)) {
    throw new RangeError(
      `${opJson.at(pointer)} is a Date whose year in the zone ${JSON.stringify(zone.name)} ` +
        'is not from 0 to 9999',
    );
  }
  return `${new CalendarDate(year, month, day)}T${new TimeOfDay(hour, minute, second, ms)}`;
}

// A copy of a tagged cell, without the keys that may be left out and are
// undefined.
function tagged(cell: Record<string, unknown>, pointer: string): Record<string, unknown> {
  const read = opJson.shallowCopy(cell, pointer);
  for (const [key, member] of Object.entries(read)) {
    if (isConverted(member)) {
      const where = `${pointer}/${opJson.escapeKey(key)}`;
      throw new TypeError(
        `${opJson.at(where)} is ${opJson.kind(member)}, which a tagged cell does ` +
          'not take: give it as the cell itself, or write its text with Cell.date, Cell.time, ' +
          'Cell.datetime or Cell.error',
      );
    }
  }
  const omitted = ['style', 'result', 'array'];
  const copy = opJson.copy(read, pointer, omitted) as Record<string, unknown>;
  for (const key of omitted) {
    if (copy[key] === undefined) {
      delete copy[key];
    }
  }
  return copy;
}
