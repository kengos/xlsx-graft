import { describe, expect, it } from 'vitest';
import { Diagnostic, XlsxGraftError } from '../src/index.js';
import * as reportErrors from '../src/reportErrors.js';

describe('reportErrors.bug', () => {
  it('is an XlsxGraftError that names the status and calls it a bug of the package', () => {
    const error = reportErrors.bug(4);
    expect(error).toBeInstanceOf(XlsxGraftError);
    expect([error.name, error.message]).toEqual([
      'XlsxGraftError',
      'the engine refused a call this package built (status 4): a bug of the package',
    ]);
  });
});

describe('reportErrors.unreadable', () => {
  it('is a diagnostics_unreadable error that says why the result could not be read', () => {
    expect(reportErrors.unreadable(new TypeError('no `ok`'))).toStrictEqual(
      new Diagnostic({
        code: 'diagnostics_unreadable',
        severity: 'error',
        message: "the engine's result could not be read: no `ok`",
        args: {},
        location: {},
        decidedBy: null,
        fix: null,
      }),
    );
  });
});
