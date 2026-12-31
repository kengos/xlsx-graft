import { describe, expect, it } from 'vitest';
import {
  Diagnostic,
  WriteOutput,
  WriteOutputSheet,
  WriteOutputStop,
  WriteOutputStylesPart,
} from '../src/index.js';

describe('WriteOutput', () => {
  it('holds what it is made of, frozen, with copies of the arrays', () => {
    const workbook = new Uint8Array([80, 75]);
    const sheet = new WriteOutputSheet('Data', true, 1, 2, 'appendRows');
    const sheets = [sheet];
    const stylesPart = new WriteOutputStylesPart(2, 1);
    const carried = [new Diagnostic({ code: 'code', severity: 'warn', message: 'message' })];
    const stop = new WriteOutputStop(3, 2);
    const output = new WriteOutput(workbook, sheets, stylesPart, carried, stop);
    sheets.push(sheet);
    carried.pop();
    expect(output).toEqual({
      workbook: new Uint8Array([80, 75]),
      sheets: [{ name: 'Data', added: true, firstRow: 1, lastRow: 2, rowsOp: 'appendRows' }],
      stylesPart: { cellFormats: 2, cellFormatsAdded: 1 },
      carriedDiagnostics: [
        {
          code: 'code',
          severity: 'warn',
          message: 'message',
          detail: null,
          args: {},
          location: {},
          decidedBy: null,
          fix: null,
        },
      ],
      stop: { call: 3, item: 2 },
    });
    const frozen = [output, output.sheets, output.carriedDiagnostics, sheet, stylesPart, stop];
    expect(frozen.map((value) => Object.isFrozen(value))).toEqual(frozen.map(() => true));
  });
});
