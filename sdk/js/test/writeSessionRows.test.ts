/**
 * The row methods of a write session, from `Writer` over the real engine: the
 * lines sent, the result, and what is read of the rows.
 */

import { existsSync, readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  ClosedError,
  Diagnostic,
  WriteOutputSheet,
  WriteOutputStop,
  type WriteRow,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { fixture } from './support/engine.js';
import { failed, lines, output, saved } from './support/session.js';
import { thrown } from './support/thrown.js';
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

const ADD = '{"op":"addSheet","name":"S"}';
const one = (rows: string, keys = ''): string => `{"op":"rows","sheet":"S",${keys}"rows":${rows}}`;
const written = (first: number, last: number) =>
  saved([new WriteOutputSheet('S', true, first, last, null)]);

describe('rows', () => {
  it('sends the rows of a call as one line, arrays and row objects', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [
        ['a', 1, null],
        { row: 3, height: 30, cells: [true] },
        { row: undefined, height: undefined, cells: [] },
      ]);
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        ADD,
        one('[{"cells":["a",1,null]},{"row":3,"height":30,"cells":[true]},{"cells":[]}]'),
      ),
    );
    expect(result).toStrictEqual(written(1, 3));
  });

  it('sends `columns` with the keys of its elements unchanged, without the undefined ones', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [['a', 1]], {
        columns: [{ type: 'string', style: undefined }, { type: 'number' }],
      });
      book.rows('S', [['b']], { columns: null });
      book.rows('S', [['c']], {});
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        ADD,
        one('[{"cells":["a",1]}]', '"columns":[{"type":"string"},{"type":"number"}],'),
        one('[{"cells":["b"]}]'),
        one('[{"cells":["c"]}]'),
      ),
    );
    expect(result).toStrictEqual(written(1, 3));
  });

  it('reads the rows of a generator, and sends a line with no row for empty rows', () => {
    function* numbers(): Generator<WriteRow> {
      yield [1];
      yield [2];
    }
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', []);
      book.rows('S', numbers());
    });
    expect(spy.sent()).toBe(lines('create', ADD, one('[]'), one('[{"cells":[1]},{"cells":[2]}]')));
    expect(result).toStrictEqual(written(1, 2));
  });

  it('reads a value with both iterators as a synchronous one', () => {
    const both = {
      [Symbol.iterator]: () => [['sync']][Symbol.iterator](),
      [Symbol.asyncIterator]: vi.fn(),
    };
    writer.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', both as never);
    });
    expect(spy.sent()).toBe(lines('create', ADD, one('[{"cells":["sync"]}]')));
    expect(both[Symbol.asyncIterator]).not.toHaveBeenCalled();
  });

  it('sends `"rows":null` for null, which the engine refuses', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', null as never);
    });
    expect(spy.sent()).toBe(lines('create', ADD, one('null')));
    const wrong = new Diagnostic({
      code: 'op_invalid',
      severity: 'error',
      message: 'the op has a value that is not an array',
      args: { reason: 'wrong_type', op: 'rows', hint: 'an array' },
      location: { line: 3, pointer: '/rows' },
      decidedBy: null,
      fix: null,
    });
    expect(result).toStrictEqual(failed([wrong], new WriteOutputStop(1, null)));
  });

  it('appends and replaces the rows of a sheet the workbook had', () => {
    const appended = writer.open(MERGED, output(), (book) => {
      book.appendRows('Sheet1', [['a']], { columns: [{ type: 'string' }] });
    });
    const replaced = writer.open(MERGED, output(), (book) => {
      book.replaceRows('Sheet1', [['b'], ['c']]);
    });
    expect(spy.sent()).toBe(
      lines(
        'open',
        '{"op":"appendRows","sheet":"Sheet1","columns":[{"type":"string"}],' +
          '"rows":[{"cells":["a"]}]}',
      ) +
        lines(
          'open',
          '{"op":"replaceRows","sheet":"Sheet1","rows":[{"cells":["b"]},{"cells":["c"]}]}',
        ),
    );
    expect(appended).toStrictEqual(
      saved([new WriteOutputSheet('Sheet1', false, 9, 9, 'appendRows')], 4),
    );
    expect(replaced).toStrictEqual(
      saved([new WriteOutputSheet('Sheet1', false, 1, 2, 'replaceRows')], 4),
    );
  });
});

describe('the arguments of a row method', () => {
  const noRows = (what: string) =>
    `\`rows\` is ${what}, which is no iterable of rows: give an array of rows, [] for none`;

  async function* asynchronous(): AsyncGenerator<WriteRow> {
    yield [1];
  }

  it.each<[string, unknown, string]>([
    ['undefined', undefined, 'undefined'],
    ['a number', 5, 'a number'],
    ['a string', 'ab', 'a string'],
    ['an empty string', '', 'a string'],
    ['a promise', Promise.resolve([]), 'a Promise instance'],
    ['an object', {}, 'an object'],
  ])('throws a TypeError for rows that are %s', (_, rows, what) => {
    writer.create(output(), (book) => {
      expect(thrown(() => book.rows('S', rows as never))).toEqual(['TypeError', noRows(what)]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });

  const synchronous = (entry: string) =>
    '`rows` is an async iterable, which a synchronous `build` cannot wait for: read it in ' +
    `the async \`build\` of \`${entry}Async\``;
  const later =
    '`rows` is an async iterable, which this version does not take: collect its rows in an ' +
    'array first';
  const data = () => readFileSync(MERGED);

  it('names the async entry in the TypeError of each synchronous entry', () => {
    const errors: [string, string][] = [];
    const build = (book: WriteSession) => {
      errors.push(thrown(() => book.rows('S', asynchronous() as never)));
    };
    writer.create(output(), build);
    writer.createBytes(build);
    writer.open(MERGED, output(), build);
    writer.openBytes(data(), build);
    expect(errors).toEqual(
      ['create', 'createBytes', 'open', 'openBytes'].map((entry) => [
        'TypeError',
        synchronous(entry),
      ]),
    );
  });

  it('tells the caller of each async entry to collect the rows in an array first', async () => {
    const errors: [string, string][] = [];
    const build = async (book: WriteSession) => {
      errors.push(thrown(() => book.rows('S', asynchronous() as never)));
    };
    await writer.createAsync(output(), build);
    await writer.createBytesAsync(build);
    await writer.openAsync(MERGED, output(), build);
    await writer.openBytesAsync(data(), build);
    const expected = ['TypeError', later];
    expect(errors).toEqual([expected, expected, expected, expected]);
  });

  it.each<[string, (book: WriteSession) => void, string]>([
    [
      'no sheet',
      (book) => book.rows(undefined as never, []),
      'the value at "/sheet" is undefined, which is no JSON value',
    ],
    [
      'an option it does not have',
      (book) => book.appendRows('S', [], { column: [] } as never),
      '`options` has no key `column`',
    ],
    [
      'an element of `columns` that is undefined',
      (book) => book.replaceRows('S', [], { columns: [undefined] as never }),
      'the value at "/columns/0" is undefined, which is no JSON value',
    ],
  ])('throws a TypeError for %s', (_, call, expected) => {
    writer.create(output(), (book) => {
      expect(thrown(() => call(book))).toEqual(['TypeError', expected]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });
});

describe('reading the rows', () => {
  it('closes the iterator at a row that is refused, and sends nothing of the op', () => {
    const closed = vi.fn();
    function* rows(): Generator<WriteRow> {
      try {
        yield ['a'];
        yield 'no row' as never;
        yield ['b'];
      } finally {
        closed();
      }
    }
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [['first']]);
      expect(thrown(() => book.rows('S', rows()))).toEqual([
        'TypeError',
        'the value at "/rows/1" is a string, which is no row: a row is an array of cells, or ' +
          'an object with cells, row and height',
      ]);
      expect(closed).toHaveBeenCalledOnce();
    });
    expect(spy.sent()).toBe(lines('create', ADD, one('[{"cells":["first"]}]')));
    expect(result).toStrictEqual(written(1, 1));
  });

  it('throws the exception the iterator of the rows throws, unchanged', () => {
    const boom = new Error('boom');
    const rows = {
      // biome-ignore lint/correctness/useYield: the iterator throws before its first row.
      *[Symbol.iterator](): Generator<WriteRow> {
        throw boom;
      },
    };
    const build = (book: WriteSession) => book.rows('S', rows);
    expect(() => writer.create(output(), build)).toThrow(boom);
  });

  it('does not call [Symbol.iterator] once the session has stopped, and sends the ops held', () => {
    const iterator = vi.fn(() => [['a']][Symbol.iterator]());
    const rows = { [Symbol.iterator]: iterator };
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.rawOp({ op: 'addSheet' });
      book.rows('S', rows);
      expect(spy.sent()).toBe(`{"op":"create"}\n${ADD}\n{"op":"addSheet"}\n`);
      expect(thrown(() => book.rows(undefined as never, []))[0]).toBe('TypeError');
      expect(thrown(() => book.rows('S', 5 as never))[0]).toBe('TypeError');
      expect(thrown(() => book.rows('S', [], { x: 1 } as never))[0]).toBe('TypeError');
    });
    expect(iterator).not.toHaveBeenCalled();
    expect(result.value?.stop).toStrictEqual(new WriteOutputStop(1, null));
  });

  it('reads no rows when sending the ops held is interrupted, and saves nothing', () => {
    const overflow = new RangeError('Maximum call stack size exceeded');
    const iterator = vi.fn(() => [['a']][Symbol.iterator]());
    const path = output();
    const interrupted = (call: () => void): void => {
      try {
        call();
      } catch (error) {
        expect([(error as Error).constructor, (error as Error).cause]).toEqual([
          ClosedError,
          overflow,
        ]);
        return;
      }
      throw new Error('nothing was thrown');
    };
    interrupted(() =>
      writer.create(path, (book) => {
        book.addSheet('S');
        spy.thrownAfterSend = overflow;
        expect(() => book.rows('S', { [Symbol.iterator]: iterator })).toThrow(overflow);
        interrupted(() => book.addSheet('T'));
      }),
    );
    expect(iterator).not.toHaveBeenCalled();
    expect(spy.chunks).toEqual([`{"op":"create"}\n${ADD}\n`]);
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 1, false]);
  });

  it('sends an op the iterator writes before the line of the rows', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      function* rows(): Generator<WriteRow> {
        book.style('Head');
        yield ['a'];
      }
      book.rows('S', rows());
    });
    expect(spy.sent()).toBe(
      lines('create', ADD, '{"op":"style","name":"Head"}', one('[{"cells":["a"]}]')),
    );
    expect(result).toStrictEqual(written(1, 1));
  });
});

describe('the line of the rows of a call', () => {
  it('is refused as a whole when it is longer than maxOpsLineBytes', () => {
    const limited = new Writer({ policy: { maxOpsLineBytes: 64 } });
    const result = limited.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [['a row'], ['another row'], ['a third row']]);
    });
    const tooLong = new Diagnostic({
      code: 'op_invalid',
      severity: 'error',
      message: 'the line is longer than the 64 bytes an op may take',
      args: { reason: 'too_large', op: '', hint: '64' },
      location: { line: 3 },
      decidedBy: null,
      fix: null,
    });
    expect(result).toStrictEqual(failed([tooLong], new WriteOutputStop(1, null)));
  });

  it('is held, and sent when `stopped` is read or the session ends', () => {
    const first = `{"op":"create"}\n${ADD}\n`;
    const second = `${one('[{"cells":[1]}]')}\n`;
    writer.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [[1]]);
      // The row method sent the ops held before it, and holds its own line.
      expect(spy.chunks).toEqual([first]);
      expect(book.stopped).toBe(false);
      expect(spy.chunks).toEqual([first, second]);
      book.rows('S', [[2]]);
      expect(spy.chunks).toEqual([first, second]);
    });
    expect(spy.chunks).toEqual([first, second, `${one('[{"cells":[2]}]')}\n{"op":"save"}\n`]);
  });
});
