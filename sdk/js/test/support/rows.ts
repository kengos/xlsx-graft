/** What the tests of the rows sent in more than one op share. */

import {
  Diagnostic,
  WriteOutputSheet,
  type WriteRow,
  Writer,
  XlsxReader,
} from '../../src/index.js';
import type { Spy } from './writeSpy.js';

export const ADD = '{"op":"addSheet","name":"S"}';
export const op = (rows: string, sheet = 'S'): string =>
  `{"op":"rows","sheet":"${sheet}","rows":[${rows}]}`;
export const cells = (...values: number[]): string =>
  values.map((value) => `{"cells":[${value}]}`).join(',');
export const added = (first: number, last: number, name = 'S') =>
  new WriteOutputSheet(name, true, first, last, null);

/** A writer whose op lines of rows are at most `maxOpsLineBytes` bytes. */
export const limited = (maxOpsLineBytes: number): Writer =>
  new Writer({ policy: { maxOpsLineBytes } });

/** The rows `[from]`, `[from + 1]`, and so on, `count` of them. */
export function* numbers(count: number, from = 0): Generator<WriteRow> {
  for (let number = from; number < from + count; number++) {
    yield [number];
  }
}

/** `source`, with how many elements were read and how often `return` was called. */
export function tracked(source: Iterable<unknown>) {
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

export interface Line {
  op: string;
  sheet: string;
  rows: { row?: number; cells: unknown[] }[];
}

/** The lines of the ops named `name` that `spy` recorded. */
export function opLines(spy: Spy, name = 'rows'): string[] {
  return spy
    .sent()
    .split('\n')
    .filter((line) => line.startsWith(`{"op":"${name}"`));
}

/** For each op line: the first cell of its first row, and how many rows it holds. */
export function firstCellsAndSizes(found: string[]): [unknown, number][] {
  return found.map((line) => {
    const { rows } = JSON.parse(line) as Line;
    return [rows[0]?.cells[0], rows.length];
  });
}

/** The number and the values of each row of `sheet` of the workbook at `path`. */
export function readBack(path: string, sheet = 'S'): [number, unknown[]][] | null {
  return XlsxReader.open(path, (book) =>
    [...book.sheet(sheet).rows()].map((row): [number, unknown[]] => [row.number, [...row.values]]),
  ).value;
}

/** The rows numbered from 1, the row `i` holding the number `values[i - 1]`. */
export const numbered = (values: number[]): [number, unknown[]][] =>
  values.map((value, index) => [index + 1, [value]]);

export const range = (count: number): number[] =>
  Array.from({ length: count }, (_, index) => index);

export function refused(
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

export const unknownKey = (line: number, pointer: string): Diagnostic =>
  refused(
    'the op has a key it does not take',
    { reason: 'unknown_key', op: 'rows', hint: '' },
    { line, pointer },
  );

export const noName = (line: number): Diagnostic =>
  refused(
    'the op has no `name`',
    { reason: 'required', op: 'addSheet', hint: 'name' },
    { line, pointer: '' },
  );

/** `source` as an async iterable. */
export async function* asAsync(source: Iterable<unknown>): AsyncGenerator<WriteRow> {
  yield* source as Iterable<WriteRow>;
}

/**
 * `source` as an async iterable, with how many elements were read and how often
 * its iterator was made and `return` was called.
 */
export function asyncTracked(source: Iterable<unknown>) {
  const log = {
    opened: 0,
    read: 0,
    returned: 0,
    rows: {
      [Symbol.asyncIterator](): AsyncIterator<WriteRow> {
        log.opened += 1;
        const iterator = source[Symbol.iterator]();
        return {
          async next() {
            const result = iterator.next();
            log.read += result.done ? 0 : 1;
            return result as IteratorResult<WriteRow>;
          },
          async return() {
            log.returned += 1;
            iterator.return?.();
            return { done: true, value: undefined };
          },
        };
      },
    } satisfies AsyncIterable<WriteRow>,
  };
  return log;
}
