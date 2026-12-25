import { describe, expect, it } from 'vitest';
import * as rowsOp from '../src/rowsOp.js';
import { thrown } from './support/thrown.js';

describe('rowsOp.head', () => {
  it('is the op without its closing brace, the keys `op`, `sheet` and `columns` in order', () => {
    expect(rowsOp.head('rows', 'S', undefined)).toBe('{"op":"rows","sheet":"S"');
    expect(rowsOp.head('appendRows', 'S', { columns: [{}] })).toBe(
      '{"op":"appendRows","sheet":"S","columns":[{}]',
    );
  });
});

describe('rowsOp.nullRows', () => {
  it('is the whole line with `null` as the rows', () => {
    expect(rowsOp.nullRows('{"op":"rows","sheet":"S"')).toStrictEqual({
      json: '{"op":"rows","sheet":"S","rows":null}',
      firstItem: 0,
    });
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
