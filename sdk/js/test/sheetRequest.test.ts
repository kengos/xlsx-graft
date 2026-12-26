/** The values of the request of `describeSheet`: what this package refuses, and what it leaves to the engine. */

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { type SheetRequest, Viewer } from '../src/index.js';
import { fixture } from './support/engine.js';
import { counting, inheriting, rawJson, withHidden } from './support/objects.js';
import { thrown } from './support/thrown.js';

const TABLE = fixture('table.xlsx');
const MAX_OPTIONS_BYTES = 2 << 20;

const viewer = new Viewer();

function nested(depth: number): unknown {
  let value: unknown = 1;
  for (let i = 0; i < depth; i++) {
    value = [value];
  }
  return value;
}

// Each key, and the types its TypeError names.
const KEYS: [keyof SheetRequest, string][] = [
  ['sheet', 'a string or a number'],
  ['range', 'a string'],
  ['maxRows', 'a number'],
  ['maxColumns', 'a number'],
];

// Each entry: what the test name calls a value no key takes, what the TypeError
// calls it, and the value.
const NO_SCALARS: [string, string, unknown][] = [
  ['a function', 'a function', () => 1],
  ['a symbol', 'a symbol', Symbol('x')],
  ['a BigInt', 'a bigint', 1n],
  ['an array', 'an array', ['Data']],
  ['an array 200 deep', 'an array', nested(200)],
  ['an array of a string with a lone surrogate', 'an array', ['\uD800']],
  ['an object', 'an object', {}],
  ['an object with a toJSON method', 'an object', { toJSON: () => 1 }],
  ['a String object', 'a String instance', new String('Data')],
  ['a Number object', 'a Number instance', new Number(1)],
  ['a Date', 'a Date instance', new Date(0)],
  ['a JSON.rawJSON value', 'a JSON.rawJSON value', rawJson('1')],
];

describe.each(KEYS)('Viewer#describeSheet given a request whose `%s`', (key, takes) => {
  it.each(NO_SCALARS)(
    'is %s throws a TypeError before the workbook is opened',
    (_, kind, value) => {
      const message = `\`${key}\` is ${kind}, not ${takes}`;
      const request = { [key]: value } as SheetRequest;
      // A path with no file: opening it would give an `io` result and throw nothing.
      expect(thrown(() => viewer.describeSheet('/nowhere/book.xlsx', request))).toEqual([
        'TypeError',
        message,
      ]);
      const data = readFileSync(TABLE);
      expect(thrown(() => viewer.describeSheetBytes(data, request))).toEqual([
        'TypeError',
        message,
      ]);
    },
  );

  it.each([
    ['NaN', Number.NaN, 'NaN, which JSON has no number for'],
    ['Infinity', Number.POSITIVE_INFINITY, 'Infinity, which JSON has no number for'],
    ['-Infinity', Number.NEGATIVE_INFINITY, '-Infinity, which JSON has no number for'],
    ['a string with a lone surrogate', 'a\uD800', 'a string with a lone surrogate'],
  ])('is %s throws a RangeError before the workbook is opened', (_, value, what) => {
    const request = { [key]: value } as SheetRequest;
    expect(thrown(() => viewer.describeSheet('/nowhere/book.xlsx', request))).toEqual([
      'RangeError',
      `the value at "/request/${key}" is ${what}`,
    ]);
  });

  it('is a boolean, or a wrong string, throws a RangeError with a message of the engine', () => {
    for (const value of [true, false, key === 'sheet' ? true : 'x y']) {
      const request = { [key]: value } as unknown as SheetRequest;
      const [type, message] = thrown(() => viewer.describeSheet(TABLE, request));
      expect(type).toBe('RangeError');
      expect(message).toContain(key);
      expect(message).not.toContain('/request');
    }
  });

  it('is undefined or null is shown as one that leaves it out', () => {
    const { value } = viewer.describeSheet(TABLE);
    expect(value?.shown).toEqual(expect.any(String));
    for (const none of [undefined, null]) {
      expect(viewer.describeSheet(TABLE, { [key]: none } as SheetRequest).value).toEqual(value);
    }
  });
});

describe('Viewer#describeSheet', () => {
  it('refuses the first wrong value in the order sheet, range, maxRows, maxColumns', () => {
    const request = { maxColumns: Number.NaN, maxRows: [], range: {} } as unknown as SheetRequest;
    expect(thrown(() => viewer.describeSheet(TABLE, request))).toEqual([
      'TypeError',
      '`range` is an object, not a string',
    ]);
  });

  it('refuses a key it does not have before a wrong value', () => {
    const request = { sheet: [], maxRow: 1 } as unknown as SheetRequest;
    expect(thrown(() => viewer.describeSheet(TABLE, request))).toEqual([
      'TypeError',
      '`request` has no key `maxRow`',
    ]);
  });

  it('throws a TypeError for a request that is null', () => {
    const request = null as unknown as SheetRequest;
    expect(thrown(() => viewer.describeSheet(TABLE, request))).toEqual([
      'TypeError',
      '`request` is not an object',
    ]);
  });

  it('does not take an empty string as a key left out', () => {
    expect(viewer.describeSheet(TABLE, { sheet: '' }).error?.code).toBe('sheet_not_found');
    const [type, message] = thrown(() => viewer.describeSheet(TABLE, { range: '' }));
    expect(type).toBe('RangeError');
    expect(message).toContain('range');
  });

  it('takes a key that is not enumerable, its own or inherited', () => {
    const own = withHidden({}, 'maxRows', 1);
    for (const request of [own, inheriting(own)]) {
      expect(viewer.describeSheet(TABLE, request).value?.rows).toHaveLength(1);
    }
  });

  it('reads a value of the request once', () => {
    const { object, reads } = counting('maxRows', 1);
    expect(viewer.describeSheet(TABLE, object).value?.rows).toHaveLength(1);
    expect(reads()).toBe(1);
  });

  it('counts the bytes of the options in UTF-8, not their characters', () => {
    const base = Buffer.byteLength('{"sheet":""}');
    const characters = Math.floor((MAX_OPTIONS_BYTES - base) / 3);
    const fits = viewer.describeSheet(TABLE, { sheet: 'あ'.repeat(characters) });
    expect(fits.error?.code).toBe('sheet_not_found');
    const sheet = 'あ'.repeat(characters + 1);
    expect(sheet.length + base).toBeLessThan(MAX_OPTIONS_BYTES);
    expect(thrown(() => viewer.describeSheet(TABLE, { sheet }))).toEqual([
      'RangeError',
      `the options are ${base + 3 * (characters + 1)} bytes of JSON; the engine takes ${MAX_OPTIONS_BYTES}`,
    ]);
  });
});
