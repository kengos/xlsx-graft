/** A date of a workbook's properties as the engine takes it. Not exported from the package. */

import { types } from 'node:util';

/**
 * `value` in UTC as `YYYY-MM-DDThh:mm:ssZ`, anything finer than a second cut
 * off; `null` for `null` and `undefined`. `name` is the option that holds it.
 *
 * Throws a TypeError for a value that is not a `Date`, and a RangeError for an
 * invalid one and for a year that four digits cannot write (before 0 or after
 * 9999).
 */
export function text(value: unknown, name: string): string | null {
  if (value === null || value === undefined) {
    return null;
  }
  if (!types.isDate(value)) {
    throw new TypeError(`\`${name}\` is not a Date`);
  }
  // The instant alone: a class derived from Date, such as one that has a time
  // zone, may have a toISOString that does not write UTC.
  const instant = new Date(value);
  const year = instant.getUTCFullYear();
  if (!(year >= 0 && year <= 9999)) {
    throw new RangeError(`\`${name}\` is an invalid Date or its year is not from 0 to 9999`);
  }
  return `${instant.toISOString().slice(0, 19)}Z`;
}
