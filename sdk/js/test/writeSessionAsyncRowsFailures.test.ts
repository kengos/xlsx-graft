/**
 * What an async session does when a row method given an async iterable is
 * rejected or stops reading, and after `build` has ended.
 */

import { existsSync } from 'node:fs';
import { setImmediate as nextTurn } from 'node:timers/promises';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { type AsyncWriteSession, ClosedError, type WriteRow, Writer } from '../src/index.js';
import { manual, settled, unhandled } from './support/promises.js';
import { ADD, asAsync, asyncTracked, limited, op } from './support/rows.js';
import { lines, output } from './support/session.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const writer = new Writer();
let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
});

const notSaved = (path: string): unknown[] => [spy.finished, spy.closed, existsSync(path)];

describe('a session whose row method was rejected', () => {
  const boom = new Error('boom');
  const failing = (reason: unknown): AsyncIterable<WriteRow> => ({
    [Symbol.asyncIterator]: () => ({ next: () => Promise.reject(reason) }),
  });

  it.each([
    ['throws an Error', boom],
    ['rejects with `undefined`', undefined],
  ])(
    'is not saved when `build` catches the exception of an iterator that %s',
    async (_, reason) => {
      const path = output();
      let caught: [string, unknown] = ['', null];
      let stopped: boolean | undefined;
      const outcome = await settled(
        writer.createAsync(path, async (book) => {
          book.addSheet('S');
          caught = await settled(book.rows('S', failing(reason)));
          book.addSheet('T');
          stopped = book.stopped;
        }),
      );
      expect([stopped, caught[0], outcome[0]]).toEqual([false, 'rejected', 'rejected']);
      expect(caught[1]).toBe(reason);
      expect(outcome[1]).toBe(reason);
      expect(spy.sent()).toBe(`{"op":"create"}\n${ADD}\n{"op":"addSheet","name":"T"}\n`);
      expect(notSaved(path)).toEqual([0, 1, false]);
    },
  );

  it.each<[string, unknown, string]>([
    [
      'row',
      'no row',
      'the value at "/rows/1" is a string, which is no row: a row is an array of cells, or ' +
        'an object with cells, row and height',
    ],
    ['cell', [undefined], 'the value at "/rows/1/cells/0" is undefined; an empty cell is null'],
  ])('is not saved for a refused %s, and the iterator is closed', async (_, wrong, message) => {
    const source = asyncTracked([[1], wrong, [2]]);
    let caught: [string, unknown] = ['', null];
    const outcome = await settled(
      writer.createAsync(output(), async (book) => {
        book.addSheet('S');
        caught = await settled(book.rows('S', source.rows));
      }),
    );
    expect([(caught[1] as Error).constructor, (caught[1] as Error).message]).toEqual([
      TypeError,
      message,
    ]);
    expect(outcome[1]).toBe(caught[1]);
    expect([source.read, source.returned, spy.finished]).toEqual([2, 1, 0]);
  });

  it.each<[string, (book: AsyncWriteSession) => Promise<void>, string]>([
    [
      'an option it does not have',
      (book) => book.rows('S', asAsync([]), { column: [] } as never),
      '`options` has no key `column`',
    ],
    [
      'no sheet',
      (book) => book.replaceRows(undefined as never, asAsync([])),
      'the value at "/sheet" is undefined, which is no JSON value',
    ],
  ])('rejects, and throws nothing, for %s', async (_, call, message) => {
    let returned: Promise<void> | undefined;
    const outcome = await settled(
      writer.createAsync(output(), async (book) => {
        returned = call(book);
        await settled(returned);
      }),
    );
    const caught = await settled(returned as Promise<void>);
    expect([(caught[1] as Error).constructor, (caught[1] as Error).message]).toEqual([
      TypeError,
      message,
    ]);
    expect(outcome[1]).toBe(caught[1]);
    expect(spy.sent()).toBe('');
  });

  it('rejects with the first of two exceptions', async () => {
    const second = new Error('second');
    const outcome = await settled(
      writer.createAsync(output(), async (book) => {
        await settled(book.rows('S', failing(boom)));
        await settled(book.rows('S', failing(second)));
      }),
    );
    expect(outcome[1]).toBe(boom);
  });

  it('rejects with the reason of `build` when `build` is rejected', async () => {
    const reason = new Error('build');
    const outcome = await settled(
      writer.createAsync(output(), async (book) => {
        await settled(book.rows('S', failing(boom)));
        throw reason;
      }),
    );
    expect(outcome[1]).toBe(reason);
  });

  it('rejects with that exception rather than for a row method still reading', async () => {
    const outcome = await settled(
      writer.createAsync(output(), async (book) => {
        await settled(book.rows('S', failing(boom)));
        book.rows('S', manual().rows);
      }),
    );
    expect(outcome[1]).toBe(boom);
  });

  it('rejects with the ClosedError of an interrupted session first', async () => {
    const overflow = new RangeError('Maximum call stack size exceeded');
    async function* rows(): AsyncGenerator<WriteRow> {
      yield [1];
      yield [2];
      spy.thrownAfterSend = overflow;
      yield [3];
    }
    let caught: [string, unknown] = ['', null];
    const outcome = await settled(
      limited(62).createAsync(output(), async (book) => {
        book.addSheet('S');
        caught = await settled(book.rows('S', rows()));
      }),
    );
    expect(caught[1]).toBe(overflow);
    const error = outcome[1] as Error;
    expect([error.constructor, error.message, error.cause]).toEqual([
      ClosedError,
      'an exception interrupted the write session while it held or sent an op, so nothing is ' +
        'saved; run the whole write again',
      overflow,
    ]);
  });

  it('is saved when the rows that failed were a synchronous iterable', async () => {
    const result = await writer.createAsync(output(), async (book) => {
      book.addSheet('S');
      expect(() => book.rows('S', ['no row' as never])).toThrow(TypeError);
    });
    expect(spy.sent()).toBe(lines('create', ADD));
    expect(result.success).toBe(true);
  });
});

describe('closing the async iterator', () => {
  it.each<[string, unknown, string]>([
    ['the engine stops the session', { cells: [], bogus: 1 }, 'fulfilled'],
    ['a row is refused', 'no row', 'rejected'],
  ])('is waited for by the row method when %s', async (_, wrong, state) => {
    const called = Promise.withResolvers<void>();
    const closing = Promise.withResolvers<IteratorResult<WriteRow>>();
    const rows = [wrong, [1], [2], [3]];
    let next = 0;
    const source: AsyncIterable<WriteRow> = {
      [Symbol.asyncIterator]: () => ({
        next: async () => ({ done: false, value: rows[next++] as WriteRow }),
        return: () => {
          called.resolve();
          return closing.promise;
        },
      }),
    };
    const done = vi.fn();
    // How often the row method had settled while `return()` had not.
    let early: number | undefined;
    const outcome = await settled(
      limited(62).createAsync(output(), async (book) => {
        book.addSheet('S');
        const call = book.rows('S', source);
        call.then(done, done);
        await called.promise;
        await nextTurn();
        early = done.mock.calls.length;
        closing.resolve({ done: true, value: undefined });
        await call;
      }),
    );
    expect([early, done.mock.calls.length, outcome[0]]).toEqual([0, 1, state]);
  });
});

describe('a value with both iterators', () => {
  it('is read as a synchronous one, and the row method returns nothing', async () => {
    const both = {
      [Symbol.iterator]: () => [['sync']][Symbol.iterator](),
      [Symbol.asyncIterator]: vi.fn(),
    };
    await writer.createAsync(output(), async (book) => {
      book.addSheet('S');
      expect(book.rows('S', both)).toBeUndefined();
    });
    expect(spy.sent()).toBe(lines('create', ADD, op('{"cells":["sync"]}')));
    expect(both[Symbol.asyncIterator]).not.toHaveBeenCalled();
  });
});

describe('a session used after `build` ended', () => {
  async function kept(): Promise<AsyncWriteSession> {
    let session: AsyncWriteSession | undefined;
    await writer.createBytesAsync(async (book) => {
      session = book;
    });
    return session as AsyncWriteSession;
  }

  it('rejects the row method with a ClosedError, and reads nothing', async () => {
    const book = await kept();
    const source = asyncTracked([[1]]);
    await expect(book.rows('S', source.rows)).rejects.toStrictEqual(
      new ClosedError('the write session has ended'),
    );
    expect(source.opened).toBe(0);
  });

  it('leaves the rejection of a row method not awaited unhandled', async () => {
    const book = await kept();
    const found = await unhandled(async () => {
      book.rows('S', asAsync([[1]]));
    });
    expect(found).toStrictEqual([new ClosedError('the write session has ended')]);
  });
});
