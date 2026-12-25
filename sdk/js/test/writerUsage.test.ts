/** A `Writer` as a caller writes it, with the public names alone. */

import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  type AsyncWriteSession,
  type WriteBuild,
  Writer,
  type WriteSession,
  XlsxReader,
} from '../src/index.js';

const writer = new Writer();

function scratch(name: string): string {
  return join(mkdtempSync(join(tmpdir(), 'xlsx-graft-')), name);
}

function fill(book: WriteSession, rows: readonly (string | number)[][]): void {
  book.rawOp({ op: 'addSheet', name: 'Sales' });
  if (book.stopped) return;
  book.rawOp({ op: 'rows', sheet: 'Sales', rows: rows.map((cells) => ({ cells })) });
}

function sales(path: string): unknown {
  return XlsxReader.open(path, (book) => [...book.sheet('Sales').rows()].map((row) => row.values))
    .value;
}

/** A caller's own wrapper around `create`. */
function save(path: string, build: (book: WriteSession) => void): boolean {
  return writer.create(path, build).success;
}

describe('a caller of Writer', () => {
  it('writes a workbook and reads it back', () => {
    const path = scratch('sales.xlsx');
    const result = writer.create(path, { created: new Date() }, (book) => {
      fill(book, [
        ['tea', 3],
        ['coffee', 5],
      ]);
    });
    expect([result.success, result.error, result.diagnostics]).toEqual([true, null, []]);
    expect(sales(path)).toEqual([
      ['tea', 3],
      ['coffee', 5],
    ]);
    expect(save(scratch('wrapped.xlsx'), (book) => fill(book, [['tea', 1]]))).toBe(true);
  });

  it('edits a workbook in memory, in an async build that awaits the rows it appends', async () => {
    const made = writer.createBytes((book) => fill(book, [['tea', 3]]));
    const edited = await writer.openBytesAsync(
      made.value?.workbook as Uint8Array,
      { modified: new Date(), rules: { targets: ['excel >= 2016'] } },
      async (book: AsyncWriteSession) => {
        const rows = await Promise.resolve([{ row: 2, cells: ['coffee', 5] }]);
        book.rawOp({ op: 'appendRows', sheet: 'Sales', rows });
      },
    );
    expect([edited.success, edited.diagnostics]).toEqual([true, []]);
    const read = XlsxReader.openBytes(edited.value?.workbook as Uint8Array, (book) =>
      [...book.sheet('Sales').rows()].map((row) => row.values),
    );
    expect(read.value).toEqual([
      ['tea', 3],
      ['coffee', 5],
    ]);
  });

  it('reads where the engine stopped, and the names of the sheets written', () => {
    const stopped = writer.createBytes((book) => {
      book.rawOp({ op: 'addSheet', name: 'Sales' });
      book.rawOp({ op: 'addSheet' });
    });
    expect([stopped.success, stopped.value?.stop?.call]).toEqual([false, 1]);
    const made = writer.createBytes((book) => fill(book, [['tea', 3]]));
    expect(made.value?.sheets.map((sheet) => sheet.name)).toEqual(['Sales']);
  });

  it('is told by the types about a build or options an entry does not take', () => {
    // Never called: each line is here for the type check alone.
    const mistakes = (path: string): void => {
      // @ts-expect-error: `create` takes no async build.
      writer.create(path, async (book) => book.rawOp({}));
      // @ts-expect-error: nor with options.
      writer.create(path, {}, async (book: WriteSession) => book.rawOp({}));
      // @ts-expect-error: `create` takes no generator.
      writer.create(path, function* (book: WriteSession) {
        yield book;
      });
      // @ts-expect-error: `createAsync` takes a build that returns a promise.
      writer.createAsync(path, (book: AsyncWriteSession) => book.rawOp({}));
      // @ts-expect-error: an opened workbook keeps its created date.
      writer.open(path, path, { created: new Date() }, (book) => book.rawOp({}));
      // @ts-expect-error: a key that is no option.
      writer.create(path, { creator: 'me' }, (book) => book.rawOp({}));
      // @ts-expect-error: the rules go under `rules`.
      writer.create(path, { targets: ['excel >= 2016'] }, (book) => book.rawOp({}));
    };
    const build: WriteBuild<void> = (book) => fill(book, []);
    expect([typeof mistakes, writer.createBytes(build).success]).toEqual(['function', true]);
  });
});
