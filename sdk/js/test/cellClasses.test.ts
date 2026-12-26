/** What the constructors of the cell value classes take. */

import { describe, expect, it } from 'vitest';
import { CalendarDate, CellError, TimeOfDay } from '../src/index.js';
import { thrown } from './support/thrown.js';

type Numbers = readonly number[];

const date = (parts: readonly unknown[]): CalendarDate =>
  new CalendarDate(...(parts as [number, number, number]));
const time = (parts: readonly unknown[]): TimeOfDay =>
  new TimeOfDay(...(parts as [number, number, number, number]));

// Each entry: the name of a part, the class it is a part of, where it is among
// the arguments, arguments that are taken, and the range the message names.
const PARTS: [string, (parts: readonly unknown[]) => object, number, Numbers, string][] = [
  ['year', date, 0, [2026, 1, 15], '1 to 9999'],
  ['month', date, 1, [2026, 1, 15], '1 to 12'],
  ['day', date, 2, [2026, 1, 15], '1 to 31 (2026-01)'],
  ['hour', time, 0, [18, 30, 5, 250], '0 to 23'],
  ['minute', time, 1, [18, 30, 5, 250], '0 to 59'],
  ['second', time, 2, [18, 30, 5, 250], '0 to 59'],
  ['millisecond', time, 3, [18, 30, 5, 250], '0 to 999'],
];

describe.each(PARTS)('the part `%s`', (name, make, index, taken, range) => {
  it.each<[unknown, string]>([
    ['1', 'a string'],
    [1n, 'a bigint'],
    [null, 'null'],
    [undefined, 'undefined'],
    [true, 'a boolean'],
    [new Number(1), 'a Number instance'],
  ])('is refused when it is no number: %o', (value, kind) => {
    expect(thrown(() => make(taken.with(index, value as never)))).toEqual([
      'TypeError',
      `\`${name}\` is ${kind}, not a number`,
    ]);
  });

  it.each([1.5, Number.NaN, Infinity, -Infinity, -1, 10000])(
    'is refused when it is no whole number of its range: %d',
    (value) => {
      expect(thrown(() => make(taken.with(index, value)))).toEqual([
        'RangeError',
        `\`${name}\` is ${value}, not a whole number from ${range}`,
      ]);
    },
  );
});

describe('CalendarDate', () => {
  it.each([
    [[1, 1, 1], '0001-01-01'],
    [[9999, 12, 31], '9999-12-31'],
    [[2024, 2, 29], '2024-02-29'],
    [[2000, 2, 29], '2000-02-29'],
    [[2400, 2, 29], '2400-02-29'],
    [[1899, 12, 31], '1899-12-31'],
  ])('takes %j', (parts, text) => {
    const made = date(parts);
    expect([made.year, made.month, made.day]).toEqual(parts);
    expect(String(made)).toBe(text);
    expect(Object.isFrozen(made)).toBe(true);
  });

  it('takes the last day of each month, and no day after it', () => {
    const last = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for (const [i, day] of last.entries()) {
      expect(date([2026, i + 1, day]).day).toBe(day);
      expect(thrown(() => date([2026, i + 1, day + 1]))).toEqual([
        'RangeError',
        `\`day\` is ${day + 1}, not a whole number from 1 to ${day} ` +
          `(2026-${String(i + 1).padStart(2, '0')})`,
      ]);
    }
  });

  it.each([
    [[0, 1, 1], '`year` is 0, not a whole number from 1 to 9999'],
    [[2026, 0, 1], '`month` is 0, not a whole number from 1 to 12'],
    [[2026, 13, 1], '`month` is 13, not a whole number from 1 to 12'],
    [[2026, 1, 0], '`day` is 0, not a whole number from 1 to 31 (2026-01)'],
    [[1900, 2, 29], '`day` is 29, not a whole number from 1 to 28 (1900-02)'],
    [[2200, 2, 29], '`day` is 29, not a whole number from 1 to 28 (2200-02)'],
    [[2024, 2, 30], '`day` is 30, not a whole number from 1 to 29 (2024-02)'],
    [[5, 2, 29], '`day` is 29, not a whole number from 1 to 28 (0005-02)'],
    [[2026, 13, 1.5], '`month` is 13, not a whole number from 1 to 12'],
    [[0, 13, 0], '`year` is 0, not a whole number from 1 to 9999'],
  ])('refuses %j', (parts, message) => {
    expect(thrown(() => date(parts))).toEqual(['RangeError', message]);
  });
});

describe('TimeOfDay', () => {
  it.each([
    [[0, 0, 0, 0], '00:00:00.000'],
    [[23, 59, 59, 999], '23:59:59.999'],
  ])('takes %j', (parts, text) => {
    const made = time(parts);
    expect([made.hour, made.minute, made.second, made.millisecond]).toEqual(parts);
    expect(String(made)).toBe(text);
    expect(Object.isFrozen(made)).toBe(true);
  });

  it.each([
    [[24, 0, 0, 0], '`hour` is 24, not a whole number from 0 to 23'],
    [[0, 60, 0, 0], '`minute` is 60, not a whole number from 0 to 59'],
    [[0, 0, 60, 0], '`second` is 60, not a whole number from 0 to 59'],
    [[0, 0, 0, 1000], '`millisecond` is 1000, not a whole number from 0 to 999'],
    [[24, 60, 60, 1000], '`hour` is 24, not a whole number from 0 to 23'],
    [[0, 60, 60, 1000], '`minute` is 60, not a whole number from 0 to 59'],
    [[0, 0, 60, 1000], '`second` is 60, not a whole number from 0 to 59'],
  ])('refuses %j', (parts, message) => {
    expect(thrown(() => time(parts))).toEqual(['RangeError', message]);
  });
});

describe('CellError', () => {
  it('takes any string', () => {
    const texts = ['#N/A', '', '#NEW!', '\uD800'];
    expect(texts.map((text) => new CellError(text).text)).toEqual(texts);
    expect(Object.isFrozen(new CellError('#N/A'))).toBe(true);
  });

  it.each<[unknown, string]>([
    [5, 'a number'],
    [undefined, 'undefined'],
    [null, 'null'],
    [{ item: 'A' }, 'an object'],
    [['A'], 'an array'],
    [new String('#N/A'), 'a String instance'],
  ])('refuses a text that is not a string: %o', (text, kind) => {
    expect(thrown(() => new CellError(text as never))).toEqual([
      'TypeError',
      `\`text\` is ${kind}, not a string`,
    ]);
  });
});
