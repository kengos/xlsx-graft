/**
 * What an async session does while the promise a row method returned for an
 * async iterable is unsettled: the other ops, and a `build` that ends first.
 */

import { existsSync } from 'node:fs';
import { setImmediate as nextTurn } from 'node:timers/promises';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  type AsyncWriteSession,
  ClosedError,
  WriteOutputStop,
  type WriteRow,
  Writer,
} from '../src/index.js';
import { fixture } from './support/engine.js';
import { withHidden } from './support/objects.js';
import { manual, settled, unhandled } from './support/promises.js';
import { ADD, added, asAsync, cells, limited, noName, op } from './support/rows.js';
import { failed, lines, output, saved } from './support/session.js';
import { thrown } from './support/thrown.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const writer = new Writer();
let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
});

const reading = (method: string, sheet: string, call: number): string =>
  `\`${method}\` on the sheet "${sheet}" (call ${call}) is still reading its async iterable, ` +
  `so nothing was sent for this call: await the promise \`${method}\` returned before the next op`;
const ended = (method: string, sheet: string, call: number): string =>
  `\`build\` ended while \`${method}\` on the sheet "${sheet}" (call ${call}) was still reading ` +
  `its async iterable: nothing was saved; await the promise \`${method}\` returns`;

const notSaved = (path: string): unknown[] => [spy.finished, spy.closed, existsSync(path)];

describe('an op while a row method is reading its async iterable', () => {
  /** Calls three ops while the rows of call 1 are still being read. */
  async function early(book: AsyncWriteSession): Promise<void> {
    book.addSheet('S');
    const source = manual();
    const first = book.rows('S', source.rows);
    const sent = spy.sent();
    for (const call of [
      () => book.addSheet('T'),
      () => book.rawOp({ op: 'addSheet', name: 'T' }),
      () => book.rows('S', [[9]]),
      () => book.rows('S', 5 as never),
      () => book.rawOp({ op: new Date() }),
    ]) {
      expect(thrown(call)).toEqual(['TypeError', reading('rows', 'S', 1)]);
    }
    expect(book.stopped).toBe(false);
    expect(spy.sent()).toBe(sent);
    source.give([1]);
    source.end();
    await first;
  }

  it('throws a TypeError and sends nothing; the session is saved when the error is caught', async () => {
    const result = await writer.createAsync(output(), early);
    expect(spy.sent()).toBe(lines('create', ADD, op(cells(1))));
    expect(result).toStrictEqual(saved([added(1, 1)]));
  });

  it('is counted as a call', async () => {
    const result = await writer.createAsync(output(), async (book) => {
      await early(book);
      book.rawOp({ op: 'addSheet' });
    });
    expect(result).toStrictEqual(failed([noName(4)], new WriteOutputStop(7, null)));
  });

  it('that is a second row method is rejected, and the first one goes on', async () => {
    const path = output();
    let second: [string, unknown] = ['', null];
    let third: [string, string] = ['', ''];
    const outcome = await settled(
      writer.createAsync(path, async (book) => {
        book.addSheet('S');
        const source = manual();
        const first = book.rows('S', source.rows);
        // The options are wrong too: the error is the one for the row method
        // still reading.
        const other = book.appendRows('S', asAsync([[2]]), { column: [] } as never);
        second = await settled(other);
        third = thrown(() => book.addSheet('T'));
        source.end();
        await first;
      }),
    );
    expect(third).toEqual(['TypeError', reading('rows', 'S', 1)]);
    expect(second[0]).toBe('rejected');
    expect([(second[1] as Error).constructor, (second[1] as Error).message]).toEqual([
      TypeError,
      reading('rows', 'S', 1),
    ]);
    expect(outcome).toEqual(['rejected', second[1]]);
    expect(outcome[1]).toBe(second[1]);
    expect(spy.sent()).toBe(`{"op":"create"}\n${ADD}\n${op('')}\n`);
    expect(notSaved(path)).toEqual([0, 1, false]);
  });

  it('that the iterator itself writes throws a TypeError', async () => {
    const errors: [string, string][] = [];
    const result = await writer.createAsync(output(), async (book) => {
      book.addSheet('S');
      async function* rows(): AsyncGenerator<WriteRow> {
        errors.push(thrown(() => book.style('Head')));
        yield [1];
      }
      await book.rows('S', rows());
    });
    expect(errors).toEqual([
      [
        'TypeError',
        '`rows` on the sheet "S" (call 1) is still reading its async iterable, so nothing was ' +
          'sent for this call: await the promise `rows` returned before the next op',
      ],
    ]);
    expect(spy.sent()).toBe(lines('create', ADD, op(cells(1))));
    expect(result).toStrictEqual(saved([added(1, 1)]));
  });
});

describe('a `build` that ends while a row method is reading', () => {
  it('saves nothing, and the entry rejects without waiting for the iterator', async () => {
    const path = output();
    const outcome = await settled(
      writer.createAsync(path, async (book) => {
        book.addSheet('S');
        book.rows('S', manual().rows);
      }),
    );
    const error = outcome[1] as Error;
    expect([outcome[0], error.constructor, error.message]).toEqual([
      'rejected',
      TypeError,
      '`build` ended while `rows` on the sheet "S" (call 1) was still reading its async ' +
        'iterable: nothing was saved; await the promise `rows` returns',
    ]);
    expect(spy.sent()).toBe(`{"op":"create"}\n${ADD}\n`);
    expect(notSaved(path)).toEqual([0, 1, false]);
  });

  it.each<[string, unknown]>([
    ['the engine stopped the session', { cells: [], bogus: 1 }],
    ['a row was refused', 'no row'],
  ])('does not wait for a `return()` that never settles, called as %s', async (_, wrong) => {
    const called = Promise.withResolvers<void>();
    const rows = [wrong, [1]];
    let next = 0;
    const source: AsyncIterable<WriteRow> = {
      [Symbol.asyncIterator]: () => ({
        next: async () => ({ done: false, value: rows[next++] as WriteRow }),
        return: () => {
          called.resolve();
          return new Promise<IteratorResult<WriteRow>>(() => {});
        },
      }),
    };
    const path = output();
    const outcome = await settled(
      limited(62).createAsync(path, async (book) => {
        book.addSheet('S');
        book.rows('S', source);
        await called.promise;
      }),
    );
    const error = outcome[1] as Error;
    expect([outcome[0], error.constructor, error.message]).toEqual([
      'rejected',
      TypeError,
      ended('rows', 'S', 1),
    ]);
    expect(notSaved(path)).toEqual([0, 1, false]);
  });

  it('throws a ClosedError for an op, not the TypeError for the row method still reading', async () => {
    let session: AsyncWriteSession | undefined;
    await settled(
      writer.createAsync(output(), async (book) => {
        session = book;
        book.addSheet('S');
        book.rows('S', manual().rows);
      }),
    );
    expect(thrown(() => (session as AsyncWriteSession).addSheet('T'))).toEqual([
      'ClosedError',
      'the write session has ended',
    ]);
  });

  it('names the method and the sheet in the TypeError', async () => {
    const merged = fixture('merged.xlsx');
    await expect(
      writer.openAsync(merged, output(), async (book) => {
        book.appendRows('Sheet1', asAsync([[1]]));
      }),
    ).rejects.toThrow(ended('appendRows', 'Sheet1', 0));
  });

  it.each<[string, (source: ReturnType<typeof manual>) => void, number]>([
    ['the next row arrives', (source) => source.give([1]), 1],
    ['the iterator ends', (source) => source.end(), 0],
  ])('makes the row method throw a ClosedError when %s', async (_, arrive, returned) => {
    const source = manual();
    let rows: Promise<void> | undefined;
    const found = await unhandled(async () => {
      await settled(
        writer.createAsync(output(), async (book) => {
          book.addSheet('S');
          rows = book.rows('S', source.rows);
        }),
      );
      arrive(source);
      const [state, error] = await settled(rows as Promise<void>);
      expect([state, (error as Error).constructor, (error as Error).message]).toEqual([
        'rejected',
        ClosedError,
        'the write session has ended',
      ]);
    });
    expect(found).toEqual([]);
    expect(source.returned).toBe(returned);
    expect(spy.sent()).toBe(`{"op":"create"}\n${ADD}\n`);
  });
});

describe('a row method not awaited that settles before `build` ends', () => {
  it('is saved when it succeeds before the next op', async () => {
    const result = await writer.createAsync(output(), async (book) => {
      book.addSheet('S');
      book.rows('S', asAsync([[1]]));
      await nextTurn();
      book.style('Head');
    });
    expect(spy.sent()).toBe(lines('create', ADD, op(cells(1)), '{"op":"style","name":"Head"}'));
    expect(result).toStrictEqual(saved([added(1, 1)]));
  });

  it('rejects the entry, with no unhandled rejection, when it fails', async () => {
    const boom = new Error('boom');
    // biome-ignore lint/correctness/useYield: the iterator throws before its first row.
    async function* rows(): AsyncGenerator<WriteRow> {
      throw boom;
    }
    let outcome: [string, unknown] = ['', null];
    const found = await unhandled(async () => {
      outcome = await settled(
        writer.createAsync(output(), async (book) => {
          book.addSheet('S');
          book.rows('S', rows());
          await nextTurn();
        }),
      );
    });
    expect([found, outcome[0]]).toEqual([[], 'rejected']);
    expect(outcome[1]).toBe(boom);
  });
});

describe('a `sheet` that is no string', () => {
  it('is named by its kind while its rows are read, and its toJSON is not called', async () => {
    let calls = 0;
    const sheet = withHidden(['S'], 'toJSON', () => {
      calls += 1;
      return 'T';
    });
    let early: [string, string] = ['', ''];
    const outcome = await settled(
      writer.createAsync(output(), async (book) => {
        book.rows(sheet as never, manual().rows);
        early = thrown(() => book.addSheet('T'));
      }),
    );
    expect(early).toEqual([
      'TypeError',
      '`rows` on the sheet an array (call 0) is still reading its async iterable, so nothing ' +
        'was sent for this call: await the promise `rows` returned before the next op',
    ]);
    expect([outcome[0], (outcome[1] as Error).message]).toEqual([
      'rejected',
      '`build` ended while `rows` on the sheet an array (call 0) was still reading its async ' +
        'iterable: nothing was saved; await the promise `rows` returns',
    ]);
    expect(calls).toBe(0);
  });
});
