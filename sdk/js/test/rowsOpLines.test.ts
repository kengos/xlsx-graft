import { describe, expect, it } from 'vitest';
import { lineBytes, type RowsLine, RowsOpLines } from '../src/rowsOpLines.js';
import { Zone } from '../src/zone.js';
import { thrown } from './support/thrown.js';

const UTC = new Zone('UTC');
const HEAD = '{"op":"rows","sheet":"S"';

/** Every line made of `rows`, at most `limit` bytes each. */
function linesOf(rows: readonly unknown[], limit: number): RowsLine[] {
  const lines = new RowsOpLines(HEAD, UTC, limit);
  const made: RowsLine[] = [];
  for (const row of rows) {
    const line = lines.add(row);
    if (line !== null) {
      made.push(line);
    }
  }
  made.push(lines.end());
  return made;
}

const line = (rows: string, firstItem: number): RowsLine => ({
  json: `${HEAD},"rows":[${rows}]}`,
  firstItem,
});

describe('lineBytes', () => {
  it.each<[string, number]>([
    ['null', 65_536],
    ['{}', 65_536],
    ['{"maxOpsLineBytes":62}', 62],
    ['{"maxOpsLineBytes":65535}', 65_535],
    ['{"maxOpsLineBytes":65536}', 65_536],
    ['{"maxOpsLineBytes":65537}', 65_536],
    ['{"maxOpsLineBytes":1048576}', 65_536],
  ])('of the policy %s is %i', (policy, bytes) => {
    expect(lineBytes(policy)).toBe(bytes);
  });
});

describe('RowsOpLines', () => {
  const five = [[1], [2], [3], [4], [5]];

  it('makes one line of rows that fit', () => {
    expect(linesOf([[1], { cells: [2], row: 5 }], 65_536)).toStrictEqual([
      line('{"cells":[1]},{"cells":[2],"row":5}', 0),
    ]);
  });

  it('makes one line with no row of no row', () => {
    expect(linesOf([], 62)).toStrictEqual([line('', 0)]);
  });

  it('returns a line when it has taken the first row that does not fit in it', () => {
    const lines = new RowsOpLines(HEAD, UTC, 62);
    expect([lines.add([1]), lines.add([2])]).toStrictEqual([null, null]);
    expect(lines.add([3])).toStrictEqual(line('{"cells":[1]},{"cells":[2]}', 0));
    expect(lines.end()).toStrictEqual(line('{"cells":[3]}', 2));
  });

  // A line of two of these rows is 62 bytes, one of three rows is 76.
  it('numbers the first row of each line', () => {
    expect(linesOf(five, 75)).toStrictEqual([
      line('{"cells":[1]},{"cells":[2]}', 0),
      line('{"cells":[3]},{"cells":[4]}', 2),
      line('{"cells":[5]}', 4),
    ]);
  });

  it('keeps a line of exactly the limit, and splits it at one byte less', () => {
    expect(linesOf([[1], [2], [3]], 62)).toStrictEqual([
      line('{"cells":[1]},{"cells":[2]}', 0),
      line('{"cells":[3]}', 2),
    ]);
    expect(linesOf([[1], [2], [3]], 61)).toStrictEqual([
      line('{"cells":[1]}', 0),
      line('{"cells":[2]}', 1),
      line('{"cells":[3]}', 2),
    ]);
  });

  // A line of one row of "あ" (3 bytes in UTF-8) is 52 bytes, one of two rows 70.
  it('counts the limit in bytes of UTF-8, not in characters', () => {
    const rows = [['あ'], ['あ']];
    expect(linesOf(rows, 70)).toStrictEqual([line('{"cells":["あ"]},{"cells":["あ"]}', 0)]);
    expect(linesOf(rows, 69)).toStrictEqual([
      line('{"cells":["あ"]}', 0),
      line('{"cells":["あ"]}', 1),
    ]);
  });

  const long = 'x'.repeat(40);
  const longRow = `{"cells":["${long}"]}`;

  it.each<[string, unknown[], RowsLine[]]>([
    ['first', [[long], [1], [2]], [line(longRow, 0), line('{"cells":[1]},{"cells":[2]}', 1)]],
    [
      'in the middle',
      [[1], [long], [2]],
      [line('{"cells":[1]}', 0), line(longRow, 1), line('{"cells":[2]}', 2)],
    ],
    ['last', [[1], [2], [long]], [line('{"cells":[1]},{"cells":[2]}', 0), line(longRow, 2)]],
  ])('gives a row over the limit that comes %s a line of its own', (_, rows, expected) => {
    expect(linesOf(rows, 62)).toStrictEqual(expected);
  });

  it('names a row by its number in all the rows in the message of an error', () => {
    expect(thrown(() => linesOf([[1], [2], [3], [undefined]], 62))).toEqual([
      'TypeError',
      'the value at "/rows/3/cells/0" is undefined; an empty cell is null',
    ]);
  });
});
