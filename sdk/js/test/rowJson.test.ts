import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import { CalendarDate, Row } from '../src/index.js';
import * as rowJson from '../src/rowJson.js';
import { Zone } from '../src/zone.js';
import { thrown } from './support/thrown.js';

const utc = new Zone('UTC');

const noRow =
  'which is no row: a row is an array of cells, or an object with cells, row and height';

describe('rowJson.text', () => {
  it('writes an array of cells as the cells of a row', () => {
    const row = Object.freeze([null, 'a', 1, new CalendarDate(2026, 1, 2)]);
    expect(rowJson.text(row, 0, utc)).toBe('{"cells":[null,"a",1,{"date":"2026-01-02"}]}');
    expect(rowJson.text([], 0, utc)).toBe('{"cells":[]}');
    expect(rowJson.text(runInNewContext('["b"]'), 0, utc)).toBe('{"cells":["b"]}');
  });

  it('writes a Date as the wall-clock time in the zone given', () => {
    const tokyo = new Zone('Asia/Tokyo');
    const date = new Date('2024-01-31T12:34:56.789Z');
    expect(rowJson.text([date], 0, tokyo)).toBe(
      '{"cells":[{"datetime":"2024-01-31T21:34:56.789"}]}',
    );
    expect(rowJson.text({ cells: [date] }, 0, tokyo)).toBe(
      '{"cells":[{"datetime":"2024-01-31T21:34:56.789"}]}',
    );
  });

  it('writes an object with its keys in their order, and the unknown ones too', () => {
    const row = Object.freeze({
      height: 30,
      cells: [new CalendarDate(2026, 1, 2)],
      row: 2,
      x_y: 1,
    });
    expect(rowJson.text(row, 0, utc)).toBe(
      '{"height":30,"cells":[{"date":"2026-01-02"}],"row":2,"x_y":1}',
    );
    expect(row.cells[0]).toBeInstanceOf(CalendarDate);
  });

  it('leaves out a row and a height that are undefined, and sends cells that are null', () => {
    expect(rowJson.text({ row: undefined, height: undefined, cells: [] }, 0, utc)).toBe(
      '{"cells":[]}',
    );
    expect(rowJson.text({ cells: null }, 0, utc)).toBe('{"cells":null}');
  });

  it.each<[string, unknown, [string, string]]>([
    ['a string', 'ab', ['TypeError', `the value at "/rows/3" is a string, ${noRow}`]],
    ['a number', 1, ['TypeError', `the value at "/rows/3" is a number, ${noRow}`]],
    ['null', null, ['TypeError', `the value at "/rows/3" is null, ${noRow}`]],
    ['undefined', undefined, ['TypeError', `the value at "/rows/3" is undefined, ${noRow}`]],
    [
      'a Row that was read',
      new Row(1, ['a']),
      ['TypeError', `the value at "/rows/3" is a Row instance, ${noRow}; give \`row.values\``],
    ],
    [
      'a Map with a symbol key',
      Object.assign(new Map(), { [Symbol('x')]: 1 }),
      ['TypeError', `the value at "/rows/3" is a Map instance, ${noRow}`],
    ],
    ['a Map', new Map(), ['TypeError', `the value at "/rows/3" is a Map instance, ${noRow}`]],
    [
      'a generator object',
      (function* () {})(),
      ['TypeError', `the value at "/rows/3" is a class instance, ${noRow}`],
    ],
    [
      'a promise',
      Promise.resolve([]),
      ['TypeError', `the value at "/rows/3" is a Promise instance, ${noRow}`],
    ],
    [
      'an object without cells',
      { row: 1 },
      [
        'TypeError',
        'the value at "/rows/3/cells" is undefined, but the cells of a row are an array, [] for ' +
          'a row with no cell',
      ],
    ],
    [
      'cells that are undefined',
      { cells: undefined },
      [
        'TypeError',
        'the value at "/rows/3/cells" is undefined, but the cells of a row are an array, [] for ' +
          'a row with no cell',
      ],
    ],
    [
      'cells that are an object',
      { cells: {} },
      [
        'TypeError',
        'the value at "/rows/3/cells" is an object, but the cells of a row are an array, [] for ' +
          'a row with no cell',
      ],
    ],
    [
      'a hole of a sparse array',
      // biome-ignore lint/suspicious/noSparseArray: the hole is what is tested.
      [1, , 3],
      ['TypeError', 'the value at "/rows/3/cells/1" is undefined; an empty cell is null'],
    ],
    [
      'an undefined cell in the `cells` of a row object',
      { cells: [1, 2, undefined] },
      ['TypeError', 'the value at "/rows/3/cells/2" is undefined; an empty cell is null'],
    ],
    [
      'a height that is NaN',
      { height: Number.NaN, cells: [] },
      ['RangeError', 'the value at "/rows/3/height" is NaN, which JSON has no number for'],
    ],
    [
      'an unknown key that is undefined',
      { cells: [], hight: undefined },
      ['TypeError', 'the value at "/rows/3/hight" is undefined, which is no JSON value'],
    ],
  ])('refuses %s', (_, row, expected) => {
    expect(thrown(() => rowJson.text(row, 3, utc))).toEqual(expected);
  });
});
