/**
 * The row methods of a write session with rows that take more than one op,
 * from `Writer` over the real engine: the lines sent, the result, the workbook
 * read back, and what is read of the rows.
 */

import { existsSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  ClosedError,
  Diagnostic,
  WriteOutputSheet,
  WriteOutputStop,
  type WriteRow,
  Writer,
  type WriteSession,
  XlsxReader,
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
const op = (rows: string, sheet = 'S'): string =>
  `{"op":"rows","sheet":"${sheet}","rows":[${rows}]}`;
const cells = (...values: number[]): string =>
  values.map((value) => `{"cells":[${value}]}`).join(',');
const added = (first: number, last: number, name = 'S') =>
  new WriteOutputSheet(name, true, first, last, null);

/** A writer whose op lines of rows are at most `maxOpsLineBytes` bytes. */
const limited = (maxOpsLineBytes: number): Writer => new Writer({ policy: { maxOpsLineBytes } });

/** The rows `[from]`, `[from + 1]`, and so on, `count` of them. */
function* numbers(count: number, from = 0): Generator<WriteRow> {
  for (let number = from; number < from + count; number++) {
    yield [number];
  }
}

/** `source`, with how many elements were read and how often `return` was called. */
function tracked(source: Iterable<unknown>) {
  const log = {
    read: 0,
    returned: 0,
    rows: {
      [Symbol.iterator](): Iterator<WriteRow> {
        const iterator = source[Symbol.iterator]();
        return {
          next() {
            const result = iterator.next();
            log.read += result.done ? 0 : 1;
            return result as IteratorResult<WriteRow>;
          },
          return() {
            log.returned += 1;
            iterator.return?.();
            return { done: true, value: undefined };
          },
        };
      },
    } satisfies Iterable<WriteRow>,
  };
  return log;
}

interface Line {
  op: string;
  sheet: string;
  rows: { row?: number; cells: unknown[] }[];
}

/** The lines of the ops named `name` that were sent. */
function opLines(name = 'rows'): string[] {
  return spy
    .sent()
    .split('\n')
    .filter((line) => line.startsWith(`{"op":"${name}"`));
}

/** For each op line: the first cell of its first row, and how many rows it holds. */
function firstCellsAndSizes(found: string[]): [unknown, number][] {
  return found.map((line) => {
    const { rows } = JSON.parse(line) as Line;
    return [rows[0]?.cells[0], rows.length];
  });
}

/** The number and the values of each row of `sheet` of the workbook at `path`. */
function readBack(path: string, sheet = 'S'): [number, unknown[]][] | null {
  return XlsxReader.open(path, (book) =>
    [...book.sheet(sheet).rows()].map((row): [number, unknown[]] => [row.number, [...row.values]]),
  ).value;
}

/** The rows numbered from 1, the row `i` holding the number `values[i - 1]`. */
const numbered = (values: number[]): [number, unknown[]][] =>
  values.map((value, index) => [index + 1, [value]]);

const range = (count: number): number[] => Array.from({ length: count }, (_, index) => index);

function refused(
  message: string,
  args: { reason: string; op: string; hint: string },
  location: { line: number; pointer?: string },
): Diagnostic {
  return new Diagnostic({
    code: 'op_invalid',
    severity: 'error',
    message,
    args,
    location,
    decidedBy: null,
    fix: null,
  });
}

const unknownKey = (line: number, pointer: string): Diagnostic =>
  refused(
    'the op has a key it does not take',
    { reason: 'unknown_key', op: 'rows', hint: '' },
    { line, pointer },
  );

const noName = (line: number): Diagnostic =>
  refused(
    'the op has no `name`',
    { reason: 'required', op: 'addSheet', hint: 'name' },
    { line, pointer: '' },
  );

describe('100,000 rows', () => {
  it('are sent in op lines of at most 65,536 bytes, each row once, and all are saved', () => {
    const path = output();
    const result = writer.create(path, (book) => {
      book.addSheet('Sheet1');
      book.rows('Sheet1', numbers(100_000), { columns: [{ type: 'number' }] });
    });
    expect(result).toStrictEqual(saved([added(1, 100_000, 'Sheet1')]));
    const found = opLines();
    const head = '{"op":"rows","sheet":"Sheet1","columns":[{"type":"number"}],"rows":[';
    expect(found).toHaveLength(28);
    expect(Math.max(...found.map((line) => Buffer.byteLength(line)))).toBe(65_536);
    expect(found.filter((line) => !line.startsWith(head))).toEqual([]);
    expect(firstCellsAndSizes(found).slice(0, 3)).toEqual([
      [0, 3916],
      [3916, 3851],
      [7767, 3761],
    ]);
    const sent = found.flatMap((line) =>
      (JSON.parse(line) as Line).rows.map((row) => row.cells[0]),
    );
    expect(sent).toEqual(range(100_000));

    const read = readBack(path, 'Sheet1') ?? [];
    expect(read).toHaveLength(100_000);
    // The first row, the rows on both sides of the first two splits, the last.
    expect([0, 3915, 3916, 7766, 7767, 99_999].map((index) => read[index])).toEqual([
      [1, [0]],
      [3916, [3915]],
      [3917, [3916]],
      [7767, [7766]],
      [7768, [7767]],
      [100_000, [99_999]],
    ]);
  });

  it('keep no more rows unsent than 10,000 rows do', () => {
    /** The most rows read and not yet sent, and the largest chunk in bytes. */
    const measured = (count: number): [number, number] => {
      spy.chunks.length = 0;
      let counted = 0;
      let sent = 0;
      let most = 0;
      function* rows(): Generator<WriteRow> {
        for (let number = 0; number < count; number++) {
          for (; counted < spy.chunks.length; counted++) {
            const chunk = spy.chunks[counted] as string;
            sent += chunk.split('{"cells":').length - 1;
          }
          most = Math.max(most, number + 1 - sent);
          yield [number];
        }
      }
      writer.createBytes((book) => {
        book.addSheet('S');
        book.rows('S', rows());
      });
      return [most, Math.max(...spy.chunks.map((chunk) => Buffer.byteLength(chunk)))];
    };
    const [fewRows, fewBytes] = measured(10_000);
    const [manyRows, manyBytes] = measured(100_000);
    // The 3,918 rows of the first op line and the row that completed it.
    expect([fewRows, manyRows]).toEqual([3919, 3919]);
    // An op line of at most 65,536 bytes and its line break.
    expect(fewBytes).toBeLessThanOrEqual(65_537);
    expect(manyBytes).toBeLessThanOrEqual(65_537);
  });
});

describe("the policy's maxOpsLineBytes", () => {
  it('splits the rows when it is small, and each op line has `columns`', () => {
    const path = output();
    const result = limited(120).create(path, (book) => {
      book.addSheet('S');
      book.rows('S', numbers(9, 1), { columns: [{ type: 'number' }] });
    });
    const withColumns = (rows: string): string =>
      `{"op":"rows","sheet":"S","columns":[{"type":"number"}],"rows":[${rows}]}`;
    expect(spy.sent()).toBe(
      lines(
        'create',
        ADD,
        withColumns(cells(1, 2, 3, 4)),
        withColumns(cells(5, 6, 7, 8)),
        withColumns(cells(9)),
      ),
    );
    expect(result).toStrictEqual(saved([added(1, 9)]));
    expect(readBack(path)).toEqual([
      [1, [1]],
      [2, [2]],
      [3, [3]],
      [4, [4]],
      [5, [5]],
      [6, [6]],
      [7, [7]],
      [8, [8]],
      [9, [9]],
    ]);
  });

  it('is read when the writer is made: a later change of the object changes nothing', () => {
    const policy = { maxOpsLineBytes: 62 };
    const small = new Writer({ policy });
    policy.maxOpsLineBytes = 1_000;
    const result = small.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [[1], [2], [3]]);
    });
    expect(spy.sent()).toBe(lines('create', ADD, op(cells(1, 2)), op(cells(3))));
    expect(result).toStrictEqual(saved([added(1, 3)]));
  });

  it('splits as with no policy when it is larger than 64 KiB', () => {
    const sent = [writer, limited(1_000_000)].map((used) => {
      spy.chunks.length = 0;
      const result = used.create(output(), (book) => {
        book.addSheet('Sheet1');
        book.rows('Sheet1', numbers(10_000));
      });
      expect(result).toStrictEqual(saved([added(1, 10_000, 'Sheet1')]));
      expect(firstCellsAndSizes(opLines())).toEqual([
        [0, 3918],
        [3918, 3852],
        [7770, 2230],
      ]);
      return spy.sent();
    });
    expect(sent[1]).toBe(sent[0]);
  });

  it('does not stop the send of one row over it: the engine refuses it, and no more is read', () => {
    const rows = [...Array(50).fill([1]), ['x'.repeat(2000)], ...Array(5).fill([2])];
    const source = tracked(rows);
    const result = limited(1_000).create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', source.rows);
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        ADD,
        op(cells(...Array(50).fill(1))),
        op(`{"cells":["${'x'.repeat(2000)}"]}`),
      ).replace('{"op":"save"}\n', ''),
    );
    const tooLong = refused(
      'the line is longer than the 1000 bytes an op may take',
      { reason: 'too_large', op: '', hint: '1000' },
      { line: 4 },
    );
    expect(result).toStrictEqual(failed([tooLong], new WriteOutputStop(1, null)));
    expect([source.read, source.returned]).toEqual([52, 1]);
  });
});

describe('stop.item', () => {
  /** 10,000 rows, the element `at` replaced by `row`. */
  function* withRow(at: number, row: unknown): Generator<unknown> {
    for (let number = 0; number < 10_000; number++) {
      yield number === at ? row : [number];
    }
  }

  it.each<[string, number, number, string, number]>([
    ['in a later op line', 5000, 4, '/rows/1082/cells/0', 7771],
    ['the first row', 0, 3, '/rows/0/cells/0', 3918],
  ])('counts the elements of all op lines: %s', (_, item, line, pointer, read) => {
    const source = tracked(withRow(item, [{ bogus: 1 }]));
    const result = writer.create(output(), (book) => {
      book.addSheet('Sheet1');
      book.rows('Sheet1', source.rows);
    });
    expect(result).toStrictEqual(failed([unknownKey(line, pointer)], new WriteOutputStop(1, item)));
    expect([source.read, source.returned]).toEqual([read, 1]);
  });

  it('is that of a row object with a key the engine does not take', () => {
    const result = limited(62).create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [[1], [2], [3], { cells: [], bogus: 1 } as never]);
    });
    expect(result).toStrictEqual(
      failed([unknownKey(5, '/rows/0/bogus')], new WriteOutputStop(1, 3)),
    );
  });

  it('is that of a row the engine refuses as a whole', () => {
    // The row after the last row a sheet can have has no row number.
    const result = limited(62).create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [[1], [2], { row: 1_048_576, cells: [3] }, [4]]);
    });
    expect(result.value?.stop).toStrictEqual(new WriteOutputStop(1, 3));
    expect(result.diagnostics.map((found) => found.location)).toEqual([
      { line: 5, pointer: '/rows/0' },
    ]);
  });

  it('is null for an error in `columns`', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.rows('S', [[1]], { columns: [{ type: 'bogus' as never }] });
    });
    expect(result.value?.stop).toStrictEqual(new WriteOutputStop(1, null));
    expect(result.diagnostics.map((found) => found.location)).toEqual([
      { line: 3, pointer: '/columns/0/type' },
    ]);
  });
});

describe('row numbers', () => {
  it('go on across op lines, and a `row` in a later op line is used', () => {
    const path = output();
    const result = limited(75).create(path, (book) => {
      book.addSheet('S');
      book.rows('S', [[1], [2], [3], { row: 10, cells: [4] }, [5], [6]]);
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        ADD,
        op(cells(1, 2)),
        op(`${cells(3)},{"row":10,"cells":[4]}`),
        op(cells(5, 6)),
      ),
    );
    expect(result).toStrictEqual(saved([added(1, 12)]));
    expect(readBack(path)).toEqual([
      [1, [1]],
      [2, [2]],
      [3, [3]],
      [10, [4]],
      [11, [5]],
      [12, [6]],
    ]);
  });
});

describe('appendRows and replaceRows', () => {
  const rows = [[1], [2], [3], [4], [5]];
  const sheet = (op: string, first: number, last: number) =>
    saved([new WriteOutputSheet('Sheet1', false, first, last, op)], 4);
  const line = (name: string, written: string): string =>
    `{"op":"${name}","sheet":"Sheet1","rows":[${written}]}`;

  it('append the rows of two op lines after those of the sheet', () => {
    const path = output();
    const result = limited(100).open(MERGED, path, (book) => {
      book.appendRows('Sheet1', rows);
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

  it('replace the rows of the sheet by those of two op lines', () => {
    const path = output();
    const result = limited(100).open(MERGED, path, (book) => {
      book.replaceRows('Sheet1', rows);
    });
    expect(spy.sent()).toBe(
      lines('open', line('replaceRows', cells(1, 2, 3)), line('replaceRows', cells(4, 5))),
    );
    expect(result).toStrictEqual(sheet('replaceRows', 1, 5));
    expect(readBack(path, 'Sheet1')).toEqual(numbered([1, 2, 3, 4, 5]));
  });

  it('send one op with no row for empty rows, which removes the rows of the sheet', () => {
    const path = output();
    const result = writer.open(MERGED, path, (book) => {
      book.replaceRows('Sheet1', numbers(0));
    });
    expect(spy.chunks).toEqual([
      '{"op":"open"}\n',
      `${line('replaceRows', '')}\n`,
      '{"op":"save"}\n',
    ]);
    expect(result).toStrictEqual(
      saved([new WriteOutputSheet('Sheet1', false, null, null, 'replaceRows')], 4),
    );
    expect(readBack(path, 'Sheet1')).toEqual([]);
  });
});

describe('an exception in the middle of the rows', () => {
  const boom = new Error('boom');
  function* refusedElement(): Generator<unknown> {
    yield* numbers(4, 1);
    yield 'no row';
    yield [6];
  }
  function* failingSource(): Generator<unknown> {
    yield* numbers(4, 1);
    throw boom;
  }
  const noRow =
    'the value at "/rows/4" is a string, which is no row: a row is an array of cells, or ' +
    'an object with cells, row and height';
  const failures: [string, () => Iterable<unknown>, [string, string], number][] = [
    ['an element that is no row', refusedElement, ['TypeError', noRow], 1],
    ['the iterator itself', failingSource, ['Error', 'boom'], 0],
  ];
  const sent = `{"op":"create"}\n${ADD}\n`;

  it.each(failures)(
    'thrown by %s: the op lines sent are saved when `build` catches it',
    (_, rows, error, returned) => {
      const source = tracked(rows());
      const path = output();
      const result = limited(62).create(path, (book) => {
        book.addSheet('S');
        expect(thrown(() => book.rows('S', source.rows))).toEqual(error);
        expect(spy.chunks).toEqual([sent, `${op(cells(1, 2))}\n`]);
      });
      expect(spy.sent()).toBe(lines('create', ADD, op(cells(1, 2))));
      expect(result).toStrictEqual(saved([added(1, 2)]));
      expect(source.returned).toBe(returned);
      expect(readBack(path)).toEqual(numbered([1, 2]));
    },
  );

  it.each(failures)('thrown by %s: nothing is saved when it leaves `build`', (_, rows, error) => {
    const path = output();
    const build = (book: WriteSession) => {
      book.addSheet('S');
      book.rows('S', rows() as Iterable<WriteRow>);
    };
    expect(thrown(() => limited(62).create(path, build))).toEqual(error);
    expect(spy.chunks).toEqual([sent, `${op(cells(1, 2))}\n`]);
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 1, false]);
  });
});

describe('ops the iterator of the rows writes on the same session', () => {
  it('are sent after the op lines sent and before the one being made', () => {
    const result = limited(62).create(output(), (book) => {
      book.addSheet('S');
      function* rows(): Generator<WriteRow> {
        yield* numbers(3, 1);
        book.style('Head');
        yield* numbers(2, 4);
      }
      book.rows('S', rows());
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        ADD,
        op(cells(1, 2)),
        '{"op":"style","name":"Head"}',
        op(cells(3, 4)),
        op(cells(5)),
      ),
    );
    expect(result).toStrictEqual(saved([added(1, 5)]));
  });

  it('may be the rows of another sheet', () => {
    const result = limited(62).create(output(), (book) => {
      book.addSheet('S');
      book.addSheet('T');
      function* rows(): Generator<WriteRow> {
        yield* numbers(3, 1);
        book.rows('T', [[9]]);
        yield [4];
      }
      book.rows('S', rows());
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        ADD,
        '{"op":"addSheet","name":"T"}',
        op(cells(1, 2)),
        op(cells(9), 'T'),
        op(cells(3, 4)),
      ),
    );
    expect(result).toStrictEqual(saved([added(1, 4), added(1, 1, 'T')]));
  });

  it.each([false, true])(
    'one the engine refuses is the `stop` of the session (`stopped` read inside: %s)',
    (reads) => {
      const seen: boolean[] = [];
      let source = tracked([]);
      const result = limited(62).create(output(), (book) => {
        book.addSheet('S');
        function* rows(): Generator<WriteRow> {
          yield* numbers(3, 1);
          book.rawOp({ op: 'addSheet' });
          if (reads) {
            seen.push(book.stopped);
          }
          yield* numbers(100, 4);
        }
        source = tracked(rows());
        book.rows('S', source.rows);
      });
      expect(result).toStrictEqual(failed([noName(4)], new WriteOutputStop(2, null)));
      expect(seen).toEqual(reads ? [true] : []);
      expect([source.read, source.returned]).toEqual([5, 1]);
    },
  );
});

describe('an interrupted session', () => {
  /** The `cause` of the ClosedError `call` throws. */
  function closedCause(call: () => unknown): unknown {
    try {
      call();
    } catch (error) {
      expect((error as Error).constructor).toBe(ClosedError);
      return (error as Error).cause;
    }
    throw new Error('nothing was thrown');
  }

  it('by the send of an op line never sends the line again and saves nothing', () => {
    const overflow = new RangeError('Maximum call stack size exceeded');
    const path = output();
    function* rows(): Generator<WriteRow> {
      yield* numbers(2, 1);
      spy.thrownAfterSend = overflow;
      yield* numbers(10, 3);
    }
    const source = tracked(rows());
    const cause = closedCause(() =>
      limited(62).create(path, (book) => {
        book.addSheet('S');
        expect(() => book.rows('S', source.rows)).toThrow(overflow);
        expect(closedCause(() => book.addSheet('T'))).toBe(overflow);
        expect(closedCause(() => book.rows('S', [[1]]))).toBe(overflow);
      }),
    );
    expect(cause).toBe(overflow);
    expect(spy.chunks).toEqual([`{"op":"create"}\n${ADD}\n`, `${op(cells(1, 2))}\n`]);
    expect([spy.finished, spy.closed, existsSync(path)]).toEqual([0, 1, false]);
    expect([source.read, source.returned]).toEqual([3, 1]);
  });

  it('by a stack overflow sends no op line twice', () => {
    let next = 0;
    let outcome: unknown;
    try {
      const result = writer.createBytes((book) => {
        book.addSheet('S');
        let written = false;
        // Goes to the end of the stack, then tries a row method at each depth
        // on the way back, each time with another row, until one returns.
        const dive = (): void => {
          try {
            dive();
          } catch {}
          if (!written) {
            try {
              book.rows('S', [[next++]]);
              written = true;
            } catch {}
          }
        };
        dive();
      });
      outcome = result.success;
    } catch (error) {
      outcome = (error as Error).constructor;
    }
    expect([true, ClosedError]).toContain(outcome);
    const sent = opLines().flatMap((line) =>
      (JSON.parse(line) as Line).rows.map((row) => row.cells[0]),
    );
    expect(sent).toEqual([...new Set(sent)]);
    if (outcome === true) {
      expect(sent).not.toEqual([]);
    }
  });
});
