/** The lines of the `cell` op. Not exported from the package. */

import * as opJson from './opJson.js';
import * as opLine from './opLine.js';
import * as optionKeys from './optionKeys.js';
import * as taggedCell from './taggedCell.js';
import type { Zone } from './zone.js';

// The keys of the op that `cell` takes from its arguments, which a cell object
// therefore must not have.
const ARGUMENTS = ['op', 'sheet', 'at'];

/**
 * The line that writes `value` to the cell `at` of `sheet`. `options` may have
 * the keys `style` and `replaceFormat`; a `replaceFormat` there is written in
 * place of that of a cell object.
 *
 * Throws a TypeError for a `value` that is `undefined`, a cell object with a
 * key that is an argument, and as {@link taggedCell.members}, {@link
 * optionKeys.read} and {@link opLine.text} do.
 */
export function cell(
  sheet: unknown,
  at: unknown,
  value: unknown,
  options: unknown,
  zone: Zone,
): string {
  const given = optionKeys.read(options, ['style', 'replaceFormat']);
  if (value === undefined) {
    throw new TypeError(
      '`value` is undefined: give null to empty the cell, or call `styleCell` to write a style ' +
        'and keep the value',
    );
  }
  const members = taggedCell.members(value, given.style as string | undefined, zone);
  const set = ARGUMENTS.find((key) => Object.hasOwn(members, key));
  if (set !== undefined) {
    throw new TypeError(`the cell has the key \`${set}\`, which \`cell\` sets from its arguments`);
  }
  const replaced = given.replaceFormat;
  return opLine.text(
    'cell',
    { sheet, at, ...members },
    replaced === undefined ? {} : { replaceFormat: replaced },
  );
}

/**
 * The line that writes the style named `style` to the cell `at` of `sheet`,
 * with no value, so the cell keeps its value. `options` may have the key
 * `replaceFormat`.
 *
 * Throws a TypeError for a `style` that is `null` or `undefined`, and as
 * {@link optionKeys.read} and {@link opLine.text} do.
 */
export function style(sheet: unknown, at: unknown, style: unknown, options: unknown): string {
  if (style === null || style === undefined) {
    throw new TypeError(
      `\`style\` is ${opJson.kind(style)}: \`styleCell\` takes the name of a style`,
    );
  }
  return opLine.text('cell', { sheet, at, style }, optionKeys.read(options, ['replaceFormat']));
}
