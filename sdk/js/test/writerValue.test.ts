/**
 * The value of the result of a write session, and where the session stopped,
 * from the public entry points of `Writer` over the real engine.
 */

import { mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  Diagnostic,
  Result,
  WriteOutput,
  WriteOutputSheet,
  WriteOutputStop,
  WriteOutputStylesPart,
  Writer,
  type WriteSession,
  XlsxReader,
} from '../src/index.js';
import { fixture } from './support/engine.js';

const writer = new Writer();

function output(): string {
  return join(mkdtempSync(join(tmpdir(), 'xlsx-graft-')), 'out.xlsx');
}

function addSheet(book: WriteSession, name: string): void {
  book.rawOp({ op: 'addSheet', name });
}

function addOneRow(book: WriteSession, op: 'rows' | 'appendRows', sheet: string): void {
  book.rawOp({ op, sheet, rows: [{ cells: ['a', 1] }] });
}

/** A successful result with no diagnostic, whose styles part has the one built-in cell format. */
function saved(workbook: Uint8Array | null, sheet: WriteOutputSheet): Result<WriteOutput> {
  const value = new WriteOutput(workbook, [sheet], new WriteOutputStylesPart(1, 0), [], null);
  return new Result(true, value, []);
}

/** A failed result: no workbook, sheet, styles part or carried diagnostic. */
function failed(diagnostics: Diagnostic[], stop: WriteOutputStop | null): Result<WriteOutput> {
  return new Result(false, new WriteOutput(null, [], null, [], stop), diagnostics);
}

/** The diagnostic for an `addSheet` op with no `name` at `line`. */
function noName(line: number): Diagnostic {
  return new Diagnostic({
    code: 'op_invalid',
    severity: 'error',
    message: 'the op has no `name`',
    args: { reason: 'required', op: 'addSheet', hint: 'name' },
    location: { line, pointer: '' },
    decidedBy: null,
    fix: null,
  });
}

/** The diagnostic for a line at `line` that is longer than the `limit` bytes it may take. */
function tooLong(limit: string, line: number): Diagnostic {
  return new Diagnostic({
    code: 'op_invalid',
    severity: 'error',
    message: `the line is longer than the ${limit} bytes an op may take`,
    args: { reason: 'too_large', op: '', hint: limit },
    location: { line },
    decidedBy: null,
    fix: null,
  });
}

function partDenied(part: string): Diagnostic {
  return new Diagnostic({
    code: 'part_denied',
    severity: 'error',
    message:
      'the part, or a relationship it declares, holds macro content, which is denied unless the ' +
      'template allows it',
    args: { kind: 'macro' },
    location: { part },
    decidedBy: { kind: 'default' },
    fix: { in: 'template', list: 'parts.allow', add: 'macro' },
  });
}

describe('the value of a write session', () => {
  it('names the sheets and the rows written, and counts the cell formats', () => {
    const result = writer.create(output(), (book) => {
      addSheet(book, 'Sheet1');
      addOneRow(book, 'rows', 'Sheet1');
    });
    expect(result).toStrictEqual(saved(null, new WriteOutputSheet('Sheet1', true, 1, 1, null)));
  });

  it('holds the workbook of a session in memory', () => {
    const created = writer.createBytes((book) => addSheet(book, 'Sheet1'));
    const first = created.value?.workbook as Uint8Array;
    const opened = writer.openBytes(first, (book) => addOneRow(book, 'appendRows', 'Sheet1'));
    const second = opened.value?.workbook as Uint8Array;
    expect([first, second].map((bytes) => Buffer.from(bytes.subarray(0, 2)).toString())).toEqual([
      'PK',
      'PK',
    ]);
    expect(created).toStrictEqual(
      saved(first, new WriteOutputSheet('Sheet1', true, null, null, null)),
    );
    expect(opened).toStrictEqual(
      saved(second, new WriteOutputSheet('Sheet1', false, 1, 1, 'appendRows')),
    );
    const names = XlsxReader.openBytes(second, (book) => book.sheets().map((sheet) => sheet.name));
    expect(names.value).toEqual(['Sheet1']);
  });

  it('has added false and the row op that named it for a sheet the workbook had', () => {
    const result = writer.open(fixture('table.xlsx'), output(), (book) =>
      addOneRow(book, 'appendRows', 'Data'),
    );
    expect(result).toStrictEqual(
      saved(null, new WriteOutputSheet('Data', false, 6, 6, 'appendRows')),
    );
  });

  it('holds the findings the input workbook had too as carried diagnostics', () => {
    const result = writer.openBytes(readFileSync(fixture('macro.xlsm')), () => {});
    const workbook = result.value?.workbook as Uint8Array;
    const value = new WriteOutput(
      workbook,
      [new WriteOutputSheet('Sheet1', false, null, null, null)],
      new WriteOutputStylesPart(1, 0),
      [partDenied('/xl/workbook.xml'), partDenied('/xl/vbaProject.bin')],
      null,
    );
    expect(Buffer.from(workbook.subarray(0, 2)).toString()).toBe('PK');
    expect(result).toStrictEqual(new Result(true, value, []));
  });
});

describe('where a write session stopped', () => {
  it('counts the calls from 0, a call that threw and was caught included', () => {
    const first = writer.createBytes((book) => book.rawOp({ op: 'addSheet' }));
    const second = writer.createBytes((book) => {
      addSheet(book, 'Sheet1');
      book.rawOp({ op: 'addSheet' });
      addSheet(book, 'Sheet2');
    });
    const afterAThrow = writer.createBytes((book) => {
      expect(() => book.rawOp({ v: Number.NaN })).toThrow(RangeError);
      book.rawOp({ op: 'addSheet' });
    });
    expect(first).toStrictEqual(failed([noName(2)], new WriteOutputStop(0, null)));
    expect(second).toStrictEqual(failed([noName(3)], new WriteOutputStop(1, null)));
    expect(afterAThrow).toStrictEqual(failed([noName(2)], new WriteOutputStop(1, null)));
  });

  it('is told by an async entry too', async () => {
    const result = await writer.createBytesAsync(async (book) => {
      addSheet(book, 'Sheet1');
      await Promise.resolve();
      book.rawOp({ op: 'addSheet' });
    });
    expect(result).toStrictEqual(failed([noName(3)], new WriteOutputStop(1, null)));
  });

  it('is null when the engine stopped at the create line', () => {
    const rules = { allowFunctions: ['A'.repeat(1 << 20)] };
    const result = writer.createBytes({ rules }, (book) => addSheet(book, 'Sheet1'));
    expect(result).toStrictEqual(failed([tooLong('1048576', 1)], null));
  });

  it('is null when the engine stopped at the save line', () => {
    const limited = new Writer({ policy: { maxOpsLineBytes: 40 } });
    const dates = {
      created: new Date('2026-01-02T03:04:05Z'),
      modified: new Date('2026-02-03T04:05:06Z'),
    };
    const result = limited.createBytes(dates, (book) => addSheet(book, 'Sheet1'));
    expect(result).toStrictEqual(failed([tooLong('40', 3)], null));
  });

  it('is null for a fault the engine finds when the session ends', () => {
    const result = writer.createBytes((book) => {
      addSheet(book, 'Sheet1');
      book.rawOp({ op: 'merge', sheet: 'Sheet1', range: 'A1:B2' });
      book.rawOp({ op: 'merge', sheet: 'Sheet1', range: 'B2:C3' });
    });
    const overlap = new Diagnostic({
      code: 'op_refused',
      severity: 'error',
      message: 'the range overlaps the range `A1:B2`, which is merged before it',
      args: { reason: 'merge_overlap', op: 'merge', hint: 'A1:B2' },
      location: { line: 4, pointer: '/range' },
      decidedBy: null,
      fix: null,
    });
    expect(result).toStrictEqual(failed([overlap], null));
  });

  it('is null when the workbook written fails verification', () => {
    const stopped: boolean[] = [];
    const rules = { targets: ['excel 2016'] };
    const result = writer.createBytes({ rules }, (book) => {
      addSheet(book, 'Sheet1');
      book.rawOp({ op: 'cell', sheet: 'Sheet1', at: 'A1', formula: 'SEQUENCE(3)' });
      stopped.push(book.stopped);
    });
    const unsupported = { app: 'excel', unsupported: '2016', unverified: '', requires: '' };
    const functionUnsupported = new Diagnostic({
      code: 'target_function_unsupported',
      severity: 'error',
      message:
        'a formula calls SEQUENCE; targets lists excel versions that lack it (2016); where it ' +
        'is missing, if it is, the formula evaluates to #NAME?; 1 time(s), the first here',
      args: { ...unsupported, name: 'SEQUENCE', fallback: 'name_error', count: 1 },
      location: { part: '/xl/worksheets/sheet2.xml', place: 'A1' },
      decidedBy: { kind: 'template' },
      fix: {
        in: 'workbook',
        text: 'call a function other than SEQUENCE so the workbook works in excel',
      },
    });
    const featureUnsupported = new Diagnostic({
      code: 'target_feature_unsupported',
      severity: 'error',
      message:
        'the workbook uses dynamic_array; targets lists excel versions that lack it (2016); ' +
        'where it is missing, if it is, it is a legacy array formula of a fixed size; in 1 ' +
        'part(s), the first here',
      args: { ...unsupported, name: 'dynamic_array', fallback: 'legacy_array', count: 1 },
      location: { part: '/xl/metadata.xml' },
      decidedBy: { kind: 'template' },
      fix: { in: 'workbook', text: 'leave dynamic_array out of the workbook so it works in excel' },
    });
    expect(stopped).toEqual([false]);
    expect(result).toStrictEqual(failed([functionUnsupported, featureUnsupported], null));
  });
});
