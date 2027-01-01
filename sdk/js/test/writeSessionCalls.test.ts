/**
 * What holds for every method of a write session: the calls `stop.call`
 * counts, and a session used after its `build`.
 */

import { describe, expect, it, vi } from 'vitest';
import {
  ClosedError,
  Diagnostic,
  WriteOutputStop,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { WriteHandle } from '../src/writeHandle.js';
import { failed, output } from './support/session.js';
import { thrown } from './support/thrown.js';

const writer = new Writer();

describe('the calls of the op methods', () => {
  it('are all counted by stop.call, a call that threw included', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('S'); // 0
      book.style('Head'); // 1
      expect(() => book.styleCell('S', 'A1', null as never)).toThrow(TypeError); // 2
      expect(() => book.cell('S', 'A1', undefined as never)).toThrow(TypeError); // 3
      expect(() => book.rows('S', 5 as never)).toThrow(TypeError); // 4
      expect(() => book.addSheet('T', { x: 1 } as never)).toThrow(TypeError); // 5
      book.styleCell('S', 'A1', 'Head'); // 6
      book.rows('S', [['a']]); // 7
      book.rawOp({ op: 'merge', sheet: 'S', range: 'A2:B2' }); // 8
      book.deleteSheet('Missing'); // 9
    });
    const missing = new Diagnostic({
      code: 'op_refused',
      severity: 'error',
      message: 'the workbook has no sheet of that name, letter case aside',
      args: { reason: 'sheet_missing', op: 'deleteSheet', hint: '' },
      location: { line: 7, pointer: '/sheet' },
      decidedBy: null,
      fix: null,
    });
    expect(result).toStrictEqual(failed([missing], new WriteOutputStop(9, null)));
  });
});

describe('a call after the engine has stopped the session', () => {
  it('still throws for a mistake in its arguments, and is counted', () => {
    const numbered = vi.spyOn(WriteHandle.prototype, 'nextNumber');
    writer.createBytes((book) => {
      book.rawOp({ op: 'addSheet' });
      expect(book.stopped).toBe(true);
      expect(thrown(() => book.cell('S', 'A1', undefined as never))[0]).toBe('TypeError');
      expect(thrown(() => book.addSheet('S', { x: 1 } as never))).toEqual([
        'TypeError',
        '`options` has no key `x`',
      ]);
      expect(thrown(() => book.styleCell('S', 'A1', null as never))).toEqual([
        'TypeError',
        '`style` is null: `styleCell` takes the name of a style',
      ]);
      book.addSheet('S');
    });
    expect(numbered.mock.results.map((call) => call.value)).toEqual([0, 1, 2, 3, 4]);
    numbered.mockRestore();
  });
});

describe('a string with a lone surrogate given to an op method', () => {
  const lone = '\uD800';

  it.each<[string, (book: WriteSession) => void, string]>([
    ['the name of a sheet', (book) => book.addSheet(lone), '/name'],
    ['the sheet of a row method', (book) => book.rows(lone, []), '/sheet'],
    ['the value of a cell', (book) => book.cell('S', 'A1', lone), '/value'],
    ['a cell of a row', (book) => book.rows('S', [[lone]]), '/rows/0/cells/0'],
    ['the option `scope`', (book) => book.setDefinedName('N', 'A1', { scope: lone }), '/scope'],
    ['the option `style`', (book) => book.cell('S', 'A1', 1, { style: lone }), '/style'],
    ['a value inside an option', (book) => book.style('S', { font: { name: lone } }), '/font/name'],
  ])('throws a RangeError as %s', (_, call, pointer) => {
    writer.createBytes((book) => {
      expect(thrown(() => call(book))).toEqual([
        'RangeError',
        `the value at "${pointer}" is a string with a lone surrogate`,
      ]);
    });
  });
});

describe('a session used after build ended', () => {
  const calls: [string, (book: WriteSession) => unknown][] = [
    ['addSheet', (book) => book.addSheet('S')],
    ['renameSheet', (book) => book.renameSheet('S', 'T')],
    ['deleteSheet', (book) => book.deleteSheet('S')],
    ['moveSheet', (book) => book.moveSheet('S', 1)],
    ['setSheetState', (book) => book.setSheetState('S', 'hidden')],
    ['activateSheet', (book) => book.activateSheet('S')],
    ['setDefinedName', (book) => book.setDefinedName('N', 'A1')],
    ['removeDefinedName', (book) => book.removeDefinedName('N')],
    ['style', (book) => book.style('S')],
    ['rows', (book) => book.rows('S', [])],
    ['appendRows', (book) => book.appendRows('S', [])],
    ['replaceRows', (book) => book.replaceRows('S', [])],
    ['cell', (book) => book.cell('S', 'A1', 1)],
    ['styleCell', (book) => book.styleCell('S', 'A1', 'a')],
    ['merge', (book) => book.merge('S', 'A1:B1')],
    ['unmerge', (book) => book.unmerge('S', 'A1:B1')],
    ['columnWidth', (book) => book.columnWidth('S', 'A', 1)],
    ['rowHeight', (book) => book.rowHeight('S', 1, 1)],
    ['freezePanes', (book) => book.freezePanes('S')],
    ['protectSheet', (book) => book.protectSheet('S')],
    ['unprotectSheet', (book) => book.unprotectSheet('S')],
    ['addTable', (book) => book.addTable('S', 'T', 'A1', ['a'])],
    ['autoFilter', (book) => book.autoFilter('S', null)],
    ['hyperlink', (book) => book.hyperlink('S', 'A1', {})],
    ['note', (book) => book.note('S', 'A1', 'a')],
    ['rawOp', (book) => book.rawOp({})],
    ['stopped', (book) => book.stopped],
  ];

  it.each(calls)('throws a ClosedError from %s', (_, call) => {
    let kept: WriteSession | undefined;
    writer.createBytes((book) => {
      kept = book;
    });
    expect(() => call(kept as WriteSession)).toThrow(ClosedError);
  });
});
