import { describe, expect, it } from 'vitest';
import { Diagnostic } from '../src/diagnostic.js';
import { XlsxGraftError } from '../src/errors.js';
import { Result } from '../src/result.js';
import { WriteOutput } from '../src/writeOutput.js';
import * as writeReport from '../src/writeReport.js';

const report = (fields: object): string =>
  JSON.stringify({ ok: true, error: null, diagnostics: [], ...fields });

function failed(code: string, message: string): Result<WriteOutput> {
  return new Result<WriteOutput>(
    false,
    null,
    [],
    new Diagnostic({ code, severity: 'error', message }),
  );
}

describe('writeReport.call', () => {
  it('holds the workbook of a session in memory that is ok', () => {
    const workbook = Buffer.from('PK');
    expect(writeReport.call({ status: 0, result: report({}), workbook })).toStrictEqual(
      new Result(true, new WriteOutput(workbook, [], null, [], null)),
    );
  });

  it('holds a value for a result that is not ok, with the error of the engine', () => {
    const result = report({ ok: false, error: { code: 'io', message: 'the disk is full' } });
    expect(writeReport.call({ status: 0, result })).toStrictEqual(
      new Result(
        false,
        new WriteOutput(null, [], null, [], null),
        [],
        new Diagnostic({ code: 'io', severity: 'error', message: 'the disk is full' }),
      ),
    );
  });

  it('has no value for a result JSON it cannot read', () => {
    const result = writeReport.call({ status: 0, result: '{}' });
    expect([result.value, result.error?.code]).toEqual([null, 'diagnostics_unreadable']);
  });

  it("gives the host's message for an io status, and the package's own for a panic", () => {
    expect(writeReport.call({ status: 3, message: 'the disk is full' })).toStrictEqual(
      failed('io', 'the disk is full'),
    );
    expect(writeReport.call({ status: 2 })).toStrictEqual(
      failed('panic', 'the engine panicked; the call did not complete'),
    );
  });
});

describe('writeReport.notStarted', () => {
  it('throws an XlsxGraftError for the status of a call the package built wrongly', () => {
    expect(() => writeReport.notStarted(4)).toThrow(XlsxGraftError);
  });
});
