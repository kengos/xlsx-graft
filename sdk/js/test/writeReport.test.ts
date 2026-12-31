import { describe, expect, it, vi } from 'vitest';
import {
  Diagnostic,
  Result,
  WriteOutput,
  WriteOutputSheet,
  WriteOutputStop,
  WriteOutputStylesPart,
  XlsxGraftError,
} from '../src/index.js';
import type { Finished } from '../src/writeHandle.js';
import * as writeReport from '../src/writeReport.js';

/** A result's JSON as the engine writes it, with no sheet, styles part or diagnostic. */
const EMPTY = {
  ok: true,
  failOn: 'error',
  counts: { error: 0, warn: 0, notice: 0 },
  carriedCounts: { error: 0, warn: 0, notice: 0 },
  error: null,
  diagnostics: [],
  carriedDiagnostics: [],
  stylesPart: null,
  sheets: [],
};

const SHEET = { name: 'Data', added: false, firstRow: 4, lastRow: 5, rowsOp: 'appendRows' };

/** One diagnostic of the JSON, which `new Diagnostic` takes too. */
function record(code: string, severity: string, location: Record<string, unknown>) {
  return { code, severity, message: 'm', args: {}, location, decidedBy: null, fix: null };
}

function diagnostic(code: string, severity: string, location: Record<string, unknown>): Diagnostic {
  return new Diagnostic(record(code, severity, location));
}

/** A finished session with the status OK whose result's JSON is `EMPTY` with `fields`. */
function finished(
  fields: object,
  callAt: Finished['callAt'] = () => null,
  workbook?: Buffer,
  firstItemAt: Finished['firstItemAt'] = () => null,
): Finished {
  const result = JSON.stringify({ ...EMPTY, ...fields });
  return { status: 0, result, callAt, firstItemAt, ...(workbook && { workbook }) };
}

/** A failed result with no diagnostic and no value, whose error has `code` and `message`. */
function noValue(code: string, message: string): Result<WriteOutput> {
  const error = new Diagnostic({ code, severity: 'error', message });
  return new Result<WriteOutput>(false, null, [], error);
}

/** The value of a failed result with no carried diagnostic. */
function failedValue(stop: WriteOutputStop | null): WriteOutput {
  return new WriteOutput(null, [], null, [], stop);
}

describe('writeReport.call', () => {
  it('holds the workbook and every key of an ok result, and does not call `callAt`', () => {
    const workbook = Buffer.from('PK');
    const callAt = vi.fn(() => 0);
    const warning = record('c', 'warn', { line: 2 });
    const added = { name: 'New', added: true, firstRow: null, lastRow: null, rowsOp: null };
    const fields = {
      diagnostics: [warning],
      sheets: [added, SHEET],
      stylesPart: { cellFormats: 3, cellFormatsAdded: 2 },
      carriedDiagnostics: [record('d', 'error', { line: 9 })],
    };
    const value = new WriteOutput(
      workbook,
      [
        new WriteOutputSheet('New', true, null, null, null),
        new WriteOutputSheet('Data', false, 4, 5, 'appendRows'),
      ],
      new WriteOutputStylesPart(3, 2),
      [diagnostic('d', 'error', { line: 9 })],
      null,
    );
    const result = writeReport.call(finished(fields, callAt, workbook));
    expect(result).toStrictEqual(new Result(true, value, [new Diagnostic(warning)]));
    expect(callAt).not.toHaveBeenCalled();
  });

  it('has the stop of the call that wrote the line of an error that follows a warning', () => {
    const callAt = vi.fn(() => 6);
    const diagnostics = [record('c', 'warn', { line: 2 }), record('e', 'error', { line: 4 })];
    const result = writeReport.call(finished({ ok: false, diagnostics }, callAt));
    expect(result).toStrictEqual(
      new Result(false, failedValue(new WriteOutputStop(6, null)), [
        diagnostic('c', 'warn', { line: 2 }),
        diagnostic('e', 'error', { line: 4 }),
      ]),
    );
    expect(callAt.mock.calls).toEqual([[4]]);
  });

  it('has the stop of the first of two errors, also when `callAt` returns 0', () => {
    const callAt = vi.fn(() => 0);
    const diagnostics = [record('e', 'error', { line: 4 }), record('f', 'error', { line: 5 })];
    const result = writeReport.call(finished({ ok: false, diagnostics }, callAt));
    expect(result).toStrictEqual(
      new Result(false, failedValue(new WriteOutputStop(0, null)), [
        diagnostic('e', 'error', { line: 4 }),
        diagnostic('f', 'error', { line: 5 }),
      ]),
    );
    expect(callAt.mock.calls).toEqual([[4]]);
  });

  it('has no stop when the first error has no line, and does not call `callAt`', () => {
    const callAt = vi.fn(() => 0);
    const diagnostics = [record('e', 'error', {}), record('f', 'error', { line: 5 })];
    const result = writeReport.call(finished({ ok: false, diagnostics }, callAt));
    expect(result).toStrictEqual(
      new Result(false, failedValue(null), [
        diagnostic('e', 'error', {}),
        diagnostic('f', 'error', { line: 5 }),
      ]),
    );
    expect(callAt).not.toHaveBeenCalled();
  });

  it('has no stop for a line that no call wrote', () => {
    const callAt = vi.fn(() => null);
    const diagnostics = [record('e', 'error', { line: 1 })];
    const result = writeReport.call(finished({ ok: false, diagnostics }, callAt));
    expect(result).toStrictEqual(
      new Result(false, failedValue(null), [diagnostic('e', 'error', { line: 1 })]),
    );
    expect(callAt.mock.calls).toEqual([[1]]);
  });

  it.each<[unknown, number | null, number | null]>([
    ['/rows/3/cells/0', 0, 3],
    ['/rows/3', 0, 3],
    ['/rows/0', 0, 0],
    ['/rows/12', 0, 12],
    ['/rows/3/cells/0', 3916, 3919],
    ['/rows/0', 3916, 3916],
    ['/rows', 3916, null],
    ['/rows/', 3916, null],
    ['/rowsX/1', 3916, null],
    ['/x/rows/1', 3916, null],
    ['/rows/٣', 3916, null],
    ['/rows/3x', 3916, null],
    ['/rows/3/a\nb', 0, 3],
    ['/columns/0', 3916, null],
    [undefined, 3916, null],
    [3, 3916, null],
    ['/rows/3', null, null],
  ])(
    'has the item of the pointer %j in a line whose first item is %j: %j',
    (pointer, first, item) => {
      const location = pointer === undefined ? { line: 4 } : { line: 4, pointer };
      const diagnostics = [record('e', 'error', location)];
      const firstItemAt = vi.fn(() => first);
      const result = writeReport.call(
        finished({ ok: false, diagnostics }, () => 1, undefined, firstItemAt),
      );
      expect(result).toStrictEqual(
        new Result(false, failedValue(new WriteOutputStop(1, item)), [
          diagnostic('e', 'error', location),
        ]),
      );
      expect(firstItemAt.mock.calls).toEqual([[4]]);
    },
  );

  it('holds a value and the error of the engine for a result that is not ok', () => {
    const fields = {
      ok: false,
      error: { code: 'io', message: 'the disk is full', detail: null },
      carriedDiagnostics: [record('d', 'warn', {})],
    };
    const value = new WriteOutput(null, [], null, [diagnostic('d', 'warn', {})], null);
    const error = new Diagnostic({ code: 'io', severity: 'error', message: 'the disk is full' });
    expect(writeReport.call(finished(fields))).toStrictEqual(new Result(false, value, [], error));
  });

  it.each<[number, string | undefined, string, string]>([
    [2, undefined, 'panic', 'the engine panicked; the call did not complete'],
    [3, 'the disk is full', 'io', 'the disk is full'],
  ])('has no value for the status %i', (status, message, code, text) => {
    const result = writeReport.call({
      status,
      callAt: () => null,
      firstItemAt: () => null,
      ...(message && { message }),
    });
    expect(result).toStrictEqual(noValue(code, text));
  });

  it('throws an XlsxGraftError for the status 4, of a call the package built wrongly', () => {
    const call = () => writeReport.call({ status: 4, callAt: () => null, firstItemAt: () => null });
    expect(call).toThrow(XlsxGraftError);
    expect(call).toThrow(
      'the engine refused a call this package built (status 4): a bug of the package',
    );
  });

  const without = (record: object, key: string): object =>
    Object.fromEntries(Object.entries(record).filter(([name]) => name !== key));
  const json = (fields: object): string => JSON.stringify({ ...EMPTY, ...fields });

  it.each<[string, string, RegExp]>([
    ['is not JSON', '{', /JSON/],
    ['has no sheets', JSON.stringify(without(EMPTY, 'sheets')), /no `sheets`$/],
    ['has sheets that are not an array', json({ sheets: {} }), /`sheets` is not an array$/],
    [
      'has a sheet that is not an object',
      json({ sheets: [SHEET, null] }),
      /`sheets` has an element that is not an object$/,
    ],
    [
      'has carriedDiagnostics that are not an array',
      json({ carriedDiagnostics: 'abc' }),
      /`carriedDiagnostics` is not an array$/,
    ],
    [
      'has diagnostics that are not an array',
      json({ diagnostics: null }),
      /`diagnostics` is not an array$/,
    ],
    [
      'has an error whose location is null',
      json({ ok: false, diagnostics: [{ ...record('e', 'error', {}), location: null }] }),
      /`location` is not an object$/,
    ],
    ['has a sheet with no name', json({ sheets: [without(SHEET, 'name')] }), /no `name`$/],
    ['has a sheet with no added', json({ sheets: [without(SHEET, 'added')] }), /no `added`$/],
    [
      'has a sheet with no firstRow',
      json({ sheets: [without(SHEET, 'firstRow')] }),
      /no `firstRow`$/,
    ],
    ['has a sheet with no lastRow', json({ sheets: [without(SHEET, 'lastRow')] }), /no `lastRow`$/],
    ['has a sheet with no rowsOp', json({ sheets: [without(SHEET, 'rowsOp')] }), /no `rowsOp`$/],
    ['has no stylesPart', JSON.stringify(without(EMPTY, 'stylesPart')), /no `stylesPart`$/],
    [
      'has a stylesPart that is a number',
      json({ stylesPart: 1 }),
      /`stylesPart` is not an object$/,
    ],
    [
      'has a stylesPart that is an array',
      json({ stylesPart: [] }),
      /`stylesPart` is not an object$/,
    ],
    [
      'has a stylesPart with no cellFormatsAdded',
      json({ stylesPart: { cellFormats: 1 } }),
      /no `cellFormatsAdded`$/,
    ],
    [
      'has a diagnostic that is null',
      json({ diagnostics: [null] }),
      /`diagnostics` has an element that is not an object$/,
    ],
    [
      'has a carried diagnostic that is null',
      json({ carriedDiagnostics: [null] }),
      /`carriedDiagnostics` has an element that is not an object$/,
    ],
    [
      'has no carriedDiagnostics',
      JSON.stringify(without(EMPTY, 'carriedDiagnostics')),
      /no `carriedDiagnostics`$/,
    ],
  ])('has no value for a result that %s', (_name, result, why) => {
    const read = writeReport.call({
      status: 0,
      result,
      callAt: () => null,
      firstItemAt: () => null,
    });
    const message = read.error?.message ?? '';
    expect(message).toMatch(new RegExp(`^the engine's result could not be read: .*${why.source}`));
    expect(read).toStrictEqual(noValue('diagnostics_unreadable', message));
  });
});

describe('writeReport.notStarted', () => {
  it("gives the host's message for an io status, with no value", () => {
    expect(writeReport.notStarted(3, 'no thread')).toStrictEqual(noValue('io', 'no thread'));
  });

  it('throws an XlsxGraftError for the status of a call the package built wrongly', () => {
    expect(() => writeReport.notStarted(4)).toThrow(XlsxGraftError);
  });
});
