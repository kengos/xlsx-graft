/**
 * The members of a `cell` op that say what the cell holds. Not exported from
 * the package.
 */

import * as cellJson from './cellJson.js';
import * as opJson from './opJson.js';
import type { Zone } from './zone.js';

/**
 * A new object with the members of a tagged cell for `value`, and `style`
 * unless it is `null` or `undefined`. A plain value (null, a string, a number
 * or a boolean) is put under the key `value`. Throws as {@link cellJson.of}
 * does, and a TypeError when both the cell and `style` give a style.
 */
export function members(
  value: unknown,
  style: string | null | undefined,
  zone: Zone,
): Record<string, unknown> {
  const json = cellJson.of(value, '', 'value', zone);
  const cell = opJson.isPlainObject(json) ? json : { value: json };
  if (style === null || style === undefined) {
    return cell;
  }
  if (cell.style !== undefined) {
    throw new TypeError('the cell has a `style`, and `style` is given in the options too');
  }
  return { ...cell, style };
}
