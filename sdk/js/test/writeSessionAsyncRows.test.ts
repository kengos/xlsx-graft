/**
 * The row methods of an async session given an async iterable, from `Writer`
 * over the real engine: the lines sent, the result, the workbook read back, and
 * what is read of the rows.
 */

import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { WriteOutputSheet, WriteOutputStop, type WriteRow, Writer } from '../src/index.js';
import { fixture } from './support/engine.js';
import {
  ADD,
  added,
  asAsync,
  asyncTracked,
  cells,
  limited,
  numbered,
  numbers,
  op,
  readBack,
  unknownKey,
} from './support/rows.js';
import { failed, lines, output, saved } from './support/session.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const MERGED = fixture('merged.xlsx');
const writer = new Writer();
let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
});

const NINE: [number, unknown[]][] = numbered([1, 2, 3, 4, 5, 6, 7, 8, 9]);

describe('rows from an async iterable', () => {
  const withColumns = (rows: string): string =>
    `{"op":"rows","sheet":"S","columns":[{"type":"number"}],"rows":[${rows}]}`;
  const sent = lines(
    'create',
    ADD,
    withColumns(cells(1, 2, 3, 4)),
    withColumns(cells(5, 6, 7, 8)),
    withColumns(cells(9)),
  );

  it('are sent and saved as the same rows of a synchronous iterable are', async () => {
    const options = { columns: [{ type: 'number' as const }] };
    const syncPath = output();
    const sync = limited(120).create(syncPath, (book) => {
      book.addSheet('S');
      book.rows('S', numbers(9, 1), options);
    });
    const syncSent = spy.sent();
    spy.chunks.length = 0;
    const path = output();
    const result = await limited(120).createAsync(path, async (book) => {
      book.addSheet('S');
      await book.rows('S', asAsync(numbers(9, 1)), options);
    });
    expect([syncSent, spy.sent()]).toEqual([sent, sent]);
    expect(sync).toStrictEqual(saved([added(1, 9)]));
    expect(result).toStrictEqual(saved([added(1, 9)]));
    expect([readBack(syncPath), readBack(path)]).toEqual([NINE, NINE]);
  });

  it('are one op with no row when the iterable gives none', async () => {
    const result = await writer.createAsync(output(), async (book) => {
      book.addSheet('S');
      await book.rows('S', asAsync([]));
    });
    expect(spy.sent()).toBe(lines('create', ADD, op('')));
    expect(result).toStrictEqual(saved([added(null as never, null as never)]));
  });

  const sheet = (name: string, first: number, last: number) =>
    saved([new WriteOutputSheet('Sheet1', false, first, last, name)], 4);
  const line = (name: string, written: string): string =>
    `{"op":"${name}","sheet":"Sheet1","rows":[${written}]}`;
  const five = () => asAsync([[1], [2], [3], [4], [5]]);

  it('are appended after the rows of a sheet the workbook had', async () => {
    const path = output();
    const result = await limited(100).openAsync(MERGED, path, async (book) => {
      await book.appendRows('Sheet1', five());
    });
    expect(spy.sent()).toBe(
      lines('open', line('appendRows', cells(1, 2, 3)), line('appendRows', cells(4, 5))),
    );
    expect(result).toStrictEqual(sheet('appendRows', 9, 13));
    expect(readBack(path, 'Sheet1')?.slice(-5)).toEqual([
      [9, [1]],
      [10, [2]],
      [11, [3]],
      [12, [4]],
      [13, [5]],
    ]);
  });

  it('replace the rows of a sheet the workbook had', async () => {
    const path = output();
    const result = await limited(100).openAsync(MERGED, path, async (book) => {
      await book.replaceRows('Sheet1', five());
    });
    expect(spy.sent()).toBe(
      lines('open', line('replaceRows', cells(1, 2, 3)), line('replaceRows', cells(4, 5))),
    );
    expect(result).toStrictEqual(sheet('replaceRows', 1, 5));
    expect(readBack(path, 'Sheet1')).toEqual(numbered([1, 2, 3, 4, 5]));
  });

  it('give `stop.item` counted over all op lines, and no more rows are read', async () => {
    const source = asyncTracked([[1], [2], [3], { cells: [], bogus: 1 }, [4], [5]]);
    const result = await limited(62).createAsync(output(), async (book) => {
      book.addSheet('S');
      await book.rows('S', source.rows);
    });
    expect(result).toStrictEqual(
      failed([unknownKey(5, '/rows/0/bogus')], new WriteOutputStop(1, 3)),
    );
    expect([source.read, source.returned]).toEqual([5, 1]);
  });

  it('keep no more rows unsent for 100,000 rows than for 10,000 rows', async () => {
    /** The most rows read and not yet sent, and the largest chunk in bytes. */
    const measured = async (count: number): Promise<[number, number]> => {
      spy.chunks.length = 0;
      let counted = 0;
      let sent = 0;
      let most = 0;
      async function* rows(): AsyncGenerator<WriteRow> {
        for (let number = 0; number < count; number++) {
          for (; counted < spy.chunks.length; counted++) {
            const chunk = spy.chunks[counted] as string;
            sent += chunk.split('{"cells":').length - 1;
          }
          most = Math.max(most, number + 1 - sent);
          yield [number];
        }
      }
      await writer.createBytesAsync(async (book) => {
        book.addSheet('S');
        await book.rows('S', rows());
      });
      return [most, Math.max(...spy.chunks.map((chunk) => Buffer.byteLength(chunk)))];
    };
    const [fewRows, fewBytes] = await measured(10_000);
    const [manyRows, manyBytes] = await measured(100_000);
    // The 3,918 rows of the first op line and the row that completed it.
    expect([fewRows, manyRows]).toEqual([3919, 3919]);
    // An op line of at most 65,536 bytes and its line break.
    expect(fewBytes).toBeLessThanOrEqual(65_537);
    expect(manyBytes).toBeLessThanOrEqual(65_537);
  });

  it('are sent after all the rows of a synchronous iterable whose iterator calls the method', async () => {
    const result = await writer.createAsync(output(), async (book) => {
      book.addSheet('S');
      let inner: Promise<void> | undefined;
      function* outer(): Generator<WriteRow> {
        yield [1];
        inner = book.rows('S', asAsync([[100], [101]]));
        yield [2];
      }
      book.rows('S', outer());
      await inner;
    });
    expect(spy.sent()).toBe(lines('create', ADD, op(cells(1, 2)), op(cells(100, 101))));
    expect(result).toStrictEqual(saved([added(1, 4)]));
  });

  it('are not read once the engine has stopped the session', async () => {
    const source = asyncTracked([[1]]);
    const result = await writer.createAsync(output(), async (book) => {
      book.addSheet('S');
      book.rawOp({ op: 'addSheet' });
      await book.rows('S', source.rows);
      expect(spy.sent()).toBe(`{"op":"create"}\n${ADD}\n{"op":"addSheet"}\n`);
    });
    expect([source.opened, result.value?.stop]).toEqual([0, new WriteOutputStop(1, null)]);
  });

  it('send `"rows":null` for null, and throw for a value that is no rows', async () => {
    await writer.createAsync(output(), async (book) => {
      expect(() => book.rows('S', 5 as never)).toThrow(
        '`rows` is a number, which is no iterable of rows: give an array of rows, [] for none',
      );
      expect(book.rows('S', null as never)).toBeUndefined();
    });
    expect(spy.sent()).toBe('{"op":"create"}\n{"op":"rows","sheet":"S","rows":null}\n');
  });
});
