import { describe, expect, it } from 'vitest';
import * as rowsOp from '../src/rowsOp.js';
import { Zone } from '../src/zone.js';
import { thrown } from './support/thrown.js';

const UTC = new Zone('UTC');

describe('rowsOp.head', () => {
  it('is the op without its closing brace, the keys `op`, `sheet` and `columns` in order', () => {
    expect(rowsOp.head('rows', 'S', undefined)).toBe('{"op":"rows","sheet":"S"');
    expect(rowsOp.head('appendRows', 'S', { columns: [{}] })).toBe(
      '{"op":"appendRows","sheet":"S","columns":[{}]',
    );
  });
});

describe('rowsOp.line', () => {
  const head = '{"op":"rows","sheet":"S"';

  it('adds the rows, read one at a time, and ends the object', () => {
    expect(rowsOp.line(head, [[1], { cells: [2] }], UTC)).toBe(
      `${head},"rows":[{"cells":[1]},{"cells":[2]}]}`,
    );
    expect(rowsOp.line(head, [], UTC)).toBe(`${head},"rows":[]}`);
    expect(rowsOp.line(head, null, UTC)).toBe(`${head},"rows":null}`);
  });

  it('names a row by its number in the rows', () => {
    expect(thrown(() => rowsOp.line(head, [[1], [undefined]], UTC))).toEqual([
      'TypeError',
      'the value at "/rows/1/cells/0" is undefined; an empty cell is null',
    ]);
  });
});

describe('rowsOp.checkRows', () => {
  const check = (rows: unknown) => () => rowsOp.checkRows(rows, 'which is refused');

  it('takes an array, another iterable and null', () => {
    for (const rows of [[], new Set(), null]) {
      expect(check(rows)).not.toThrow();
    }
  });

  it('refuses an async iterable with the text it is given', () => {
    const rows = { [Symbol.asyncIterator]: () => undefined };
    expect(thrown(check(rows))).toEqual([
      'TypeError',
      '`rows` is an async iterable, which is refused',
    ]);
  });

  it.each<[unknown, string]>([
    [undefined, 'undefined'],
    ['', 'a string'],
    [1n, 'a bigint'],
    [true, 'a boolean'],
  ])('refuses %s', (rows, what) => {
    expect(thrown(check(rows))).toEqual([
      'TypeError',
      `\`rows\` is ${what}, which is no iterable of rows: give an array of rows, [] for none`,
    ]);
  });
});
