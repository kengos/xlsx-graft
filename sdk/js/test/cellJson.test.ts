import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import * as cellJson from '../src/cellJson.js';
import { CalendarDate, CellError, Row, TimeOfDay } from '../src/index.js';
import { Zone } from '../src/zone.js';
import { thrown } from './support/thrown.js';

const utc = new Zone('UTC');
const tokyo = new Zone('Asia/Tokyo');
const newYork = new Zone('America/New_York');

const json = (value: unknown, zone = utc): string =>
  JSON.stringify(cellJson.of(value, '/rows/0/cells', 2, zone));

const at = 'the value at "/rows/0/cells/2"';
const taken =
  'which is no cell value: a cell takes null, a string, a boolean, a number, a Date, a ' +
  'CalendarDate, a TimeOfDay, a CellError or a tagged cell';

describe('cellJson.of', () => {
  it('writes a plain value as it is', () => {
    expect([null, '', '007', true, false, 0, 1.5, 2 ** 60].map((v) => json(v))).toEqual([
      'null',
      '""',
      '"007"',
      'true',
      'false',
      '0',
      '1.5',
      '1152921504606847000',
    ]);
  });

  it('writes the values of this package with a tag', () => {
    expect(
      [new CalendarDate(987, 1, 2), new TimeOfDay(9, 5, 7, 42), new CellError('#N/A')].map((v) =>
        json(v),
      ),
    ).toEqual(['{"date":"0987-01-02"}', '{"time":"09:05:07.042"}', '{"error":"#N/A"}']);
  });

  it('writes a Date as the wall-clock time in the zone', () => {
    const instant = new Date('2024-01-31T12:34:56.789Z');
    expect([json(instant), json(instant, tokyo)]).toEqual([
      '{"datetime":"2024-01-31T12:34:56.789"}',
      '{"datetime":"2024-01-31T21:34:56.789"}',
    ]);
    expect(json(runInNewContext('new Date(0)'))).toBe('{"datetime":"1970-01-01T00:00:00.000"}');
  });

  it('takes the years 0 to 9999 of the wall clock in the zone', () => {
    expect(json(new Date('9999-12-31T23:59:59.999Z'))).toBe(
      '{"datetime":"9999-12-31T23:59:59.999"}',
    );
    expect(json(new Date('0000-01-01T00:00:00Z'))).toBe('{"datetime":"0000-01-01T00:00:00.000"}');
  });

  it.each<[string, Date, Zone, string]>([
    ['the year 10000 by the zone', new Date('9999-12-31T23:59:59.999Z'), tokyo, 'Asia/Tokyo'],
    ['the year -1 by the zone', new Date('0000-01-01T00:00:00Z'), newYork, 'America/New_York'],
    ['the year 10000', new Date('+010000-01-01T00:00:00Z'), utc, 'UTC'],
  ])('refuses a Date of %s', (_, date, zone, name) => {
    expect(thrown(() => json(date, zone))).toEqual([
      'RangeError',
      `${at} is a Date whose year in the zone "${name}" is not from 0 to 9999`,
    ]);
  });

  it('refuses an invalid Date', () => {
    expect(thrown(() => json(new Date(Number.NaN)))).toEqual([
      'RangeError',
      `${at} is an invalid Date`,
    ]);
  });

  it('sends a tagged cell with its keys as they are, in a copy', () => {
    const cell = Object.freeze({ number_format: 'x', zzz: [1], formula: 'A1', result: 2 });
    const copy = cellJson.of(cell, '', 'value', utc);
    expect(copy).not.toBe(cell);
    expect(JSON.stringify(copy)).toBe('{"number_format":"x","zzz":[1],"formula":"A1","result":2}');
    expect(json({})).toBe('{}');
    const bare = Object.assign(Object.create(null), { string: 'a' });
    expect([json(bare), json(runInNewContext('({ number: 1 })'))]).toEqual([
      '{"string":"a"}',
      '{"number":1}',
    ]);
  });

  it('leaves out a style, a result and an array that are undefined', () => {
    const cell = { formula: 'A1', style: undefined, result: undefined, array: undefined };
    const copy = cellJson.of(cell, '', 'value', utc);
    expect(Object.keys(copy as object)).toEqual(['formula']);
    expect(Object.keys(cell)).toEqual(['formula', 'style', 'result', 'array']);
  });

  const hint =
    'which a tagged cell does not take: give it as the cell itself, or write its text with ' +
    'Cell.date, Cell.time, Cell.datetime or Cell.error';

  it.each<[string, unknown, [string, string]]>([
    ['undefined', undefined, ['TypeError', `${at} is undefined; an empty cell is null`]],
    [
      'a BigInt',
      1n,
      [
        'TypeError',
        `${at} is a bigint; give Number(v), or Cell.string(String(v)) to keep its digits`,
      ],
    ],
    ['a symbol', Symbol('s'), ['TypeError', `${at} is a symbol, ${taken}`]],
    ['a function', () => 1, ['TypeError', `${at} is a function, ${taken}`]],
    ['an array', [1], ['TypeError', `${at} is an array, ${taken}`]],
    ['a Map', new Map(), ['TypeError', `${at} is a Map instance, ${taken}`]],
    ['a Set', new Set(), ['TypeError', `${at} is a Set instance, ${taken}`]],
    ['a Buffer', Buffer.from('a'), ['TypeError', `${at} is a Buffer instance, ${taken}`]],
    ['a boxed number', new Number(1), ['TypeError', `${at} is a Number instance, ${taken}`]],
    ['a Row that was read', new Row(1, []), ['TypeError', `${at} is a Row instance, ${taken}`]],
    [
      'a class instance',
      new (class Money {})(),
      ['TypeError', `${at} is a Money instance, ${taken}`],
    ],
    ['NaN', Number.NaN, ['RangeError', `${at} is NaN, which JSON has no number for`]],
    ['an infinity', 1 / 0, ['RangeError', `${at} is Infinity, which JSON has no number for`]],
    [
      'a negative infinity',
      -1 / 0,
      ['RangeError', `${at} is -Infinity, which JSON has no number for`],
    ],
    ['a lone surrogate', '\uD800', ['RangeError', `${at} is a string with a lone surrogate`]],
    [
      'a CellError with no text',
      new CellError(undefined as never),
      ['TypeError', 'the value at "/rows/0/cells/2/error" is undefined, which is no JSON value'],
    ],
    [
      'a CellError whose text is an object with a key that is undefined',
      new CellError({ a: undefined } as never),
      ['TypeError', 'the value at "/rows/0/cells/2/error/a" is undefined, which is no JSON value'],
    ],
    [
      'a tag that is undefined',
      { string: undefined },
      ['TypeError', 'the value at "/rows/0/cells/2/string" is undefined, which is no JSON value'],
    ],
    [
      'a misspelled tag that is undefined',
      { strnig: undefined },
      ['TypeError', 'the value at "/rows/0/cells/2/strnig" is undefined, which is no JSON value'],
    ],
    [
      'a Date inside a tagged cell',
      { date: new Date(0) },
      ['TypeError', `the value at "/rows/0/cells/2/date" is a Date instance, ${hint}`],
    ],
    [
      'a CalendarDate inside a tagged cell',
      { date: new CalendarDate(2026, 1, 2) },
      ['TypeError', `the value at "/rows/0/cells/2/date" is a CalendarDate instance, ${hint}`],
    ],
    [
      'a TimeOfDay inside a tagged cell',
      { time: new TimeOfDay(1, 2, 3, 4) },
      ['TypeError', `the value at "/rows/0/cells/2/time" is a TimeOfDay instance, ${hint}`],
    ],
    [
      'a CellError inside a tagged cell',
      { error: new CellError('#N/A') },
      ['TypeError', `the value at "/rows/0/cells/2/error" is a CellError instance, ${hint}`],
    ],
    [
      'a Date of another realm inside a tagged cell',
      { date: runInNewContext('new Date(0)') },
      ['TypeError', `the value at "/rows/0/cells/2/date" is a Date instance, ${hint}`],
    ],
    [
      'a Date under a key that a JSON pointer escapes',
      { 'a/b~c': new Date(0) },
      ['TypeError', `the value at "/rows/0/cells/2/a~1b~0c" is a Date instance, ${hint}`],
    ],
    [
      'NaN inside a tagged cell',
      { number: Number.NaN },
      ['RangeError', 'the value at "/rows/0/cells/2/number" is NaN, which JSON has no number for'],
    ],
  ])('refuses %s', (_, value, expected) => {
    expect(thrown(() => json(value))).toEqual(expected);
  });
});

describe('cellJson.of given a value of Temporal', () => {
  const temporal = (globalThis as { Temporal?: { PlainDate: { from(text: string): unknown } } })
    .Temporal;

  it.skipIf(temporal === undefined)('refuses a Temporal.PlainDate', () => {
    const date = temporal?.PlainDate.from('2026-01-02');
    expect(thrown(() => json(date))).toEqual([
      'TypeError',
      `${at} is a PlainDate instance, ${taken}`,
    ]);
  });
});

describe('cellJson.isConverted', () => {
  it('is true for a Date and the values of this package alone', () => {
    const values = [
      new Date(0),
      new CalendarDate(1, 1, 1),
      new TimeOfDay(1, 1, 1, 1),
      new CellError('#N/A'),
      'a',
      null,
      {},
    ];
    expect(values.map(cellJson.isConverted)).toEqual([true, true, true, true, false, false, false]);
  });
});
