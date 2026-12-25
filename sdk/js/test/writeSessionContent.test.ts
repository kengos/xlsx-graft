/**
 * The methods of a write session for the cells and the shape of a sheet, from
 * `Writer` over the real engine: the lines sent and the result.
 */

import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  CalendarDate,
  Cell,
  CellError,
  TimeOfDay,
  WriteOutputSheet,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { fixture } from './support/engine.js';
import { lines, output, saved } from './support/session.js';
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

const line = (at: string, members: string): string =>
  `{"op":"cell","sheet":"S","at":"${at}",${members}}`;

describe('cell', () => {
  it('writes each kind of value', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.style('Head', { font: { bold: true } });
      book.cell('S', 'A1', 'text');
      book.cell('S', 'B1', 1.5);
      book.cell('S', 'C1', true);
      book.cell('S', 'D1', new CalendarDate(2026, 12, 15));
      book.cell('S', 'E1', new TimeOfDay(13, 45, 30, 250));
      book.cell('S', 'F1', new Date('2026-12-15T13:45:30.250Z'));
      book.cell('S', 'G1', new CellError('#N/A'));
      book.cell('S', 'H1', Cell.string('007'));
      book.cell('S', 'I1', { formula: 'SUM(B1:B1)', result: 1.5 });
      book.cell('S', 'J1', 2, { style: 'Head' });
      book.cell('S', 'K1', Cell.number(3), { style: 'Head', replaceFormat: null });
      book.cell('S', 'L1', Cell.number(4, { style: 'Head' }), { style: null });
      book.cell('S', 'M1', null, { style: 'Head' });
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        '{"op":"addSheet","name":"S"}',
        '{"op":"style","name":"Head","font":{"bold":true}}',
        line('A1', '"value":"text"'),
        line('B1', '"value":1.5'),
        line('C1', '"value":true'),
        line('D1', '"date":"2026-12-15"'),
        line('E1', '"time":"13:45:30.250"'),
        line('F1', '"datetime":"2026-12-15T13:45:30.250"'),
        line('G1', '"error":"#N/A"'),
        line('H1', '"string":"007"'),
        line('I1', '"formula":"SUM(B1:B1)","result":1.5'),
        line('J1', '"value":2,"style":"Head"'),
        line('K1', '"number":3,"style":"Head"'),
        line('L1', '"number":4,"style":"Head"'),
        line('M1', '"value":null,"style":"Head"'),
      ),
    );
    expect(result).toStrictEqual(saved([new WriteOutputSheet('S', true, 1, 1, null)], 2, 1));
  });

  it('empties a cell of a sheet the workbook had, and replaces its format', () => {
    const result = writer.open(MERGED, output(), (book) => {
      book.style('Head', { font: { bold: true } });
      book.cell('Sheet1', 'A2', null);
      book.cell('Sheet1', 'B2', { value: 'x', style: 'Head' }, { replaceFormat: true });
      book.cell('Sheet1', 'C2', { value: 'y', style: 'Head', replaceFormat: false } as never, {
        replaceFormat: true,
      });
      book.cell('Sheet1', 'D2', { style: 'Head', replaceFormat: true } as never, {
        replaceFormat: null,
      });
      book.cell('Sheet1', 'E2', { style: 'Head' });
    });
    expect(spy.sent()).toBe(
      lines(
        'open',
        '{"op":"style","name":"Head","font":{"bold":true}}',
        '{"op":"cell","sheet":"Sheet1","at":"A2","value":null}',
        '{"op":"cell","sheet":"Sheet1","at":"B2","value":"x","style":"Head","replaceFormat":true}',
        '{"op":"cell","sheet":"Sheet1","at":"C2","value":"y","style":"Head","replaceFormat":true}',
        '{"op":"cell","sheet":"Sheet1","at":"D2","style":"Head","replaceFormat":true}',
        '{"op":"cell","sheet":"Sheet1","at":"E2","style":"Head"}',
      ),
    );
    expect(result).toStrictEqual(
      saved([new WriteOutputSheet('Sheet1', false, null, null, null)], 5, 1),
    );
  });

  it.each<[string, (book: WriteSession) => void, string]>([
    [
      'a value that is undefined',
      (book) => book.cell('S', 'A1', undefined as never),
      '`value` is undefined: give null to empty the cell, or call `styleCell` to write a ' +
        'style and keep the value',
    ],
    [
      'no value',
      (book) => (book.cell as (sheet: string, at: string) => void)('S', 'A1'),
      '`value` is undefined: give null to empty the cell, or call `styleCell` to write a ' +
        'style and keep the value',
    ],
    [
      'a style given twice',
      (book) => book.cell('S', 'A1', Cell.number(1, { style: 'a' }), { style: 'b' }),
      'the cell has a `style`, and `style` is given in the options too',
    ],
    [
      'a cell object with `op`',
      (book) => book.cell('S', 'A1', { value: 1, op: 'x' } as never),
      'the cell has the key `op`, which `cell` sets from its arguments',
    ],
    [
      'a cell object with `sheet`',
      (book) => book.cell('S', 'A1', { value: 1, sheet: 'T' } as never),
      'the cell has the key `sheet`, which `cell` sets from its arguments',
    ],
    [
      'a cell object with `at`',
      (book) => book.cell('S', 'A1', { value: 1, at: 'B1' } as never),
      'the cell has the key `at`, which `cell` sets from its arguments',
    ],
    [
      'no sheet',
      (book) => book.cell(undefined as never, 'A1', 1),
      'the value at "/sheet" is undefined, which is no JSON value',
    ],
    [
      'no cell reference',
      (book) => book.cell('S', undefined as never, 1),
      'the value at "/at" is undefined, which is no JSON value',
    ],
    [
      'an option it does not have',
      (book) => book.cell('S', 'A1', 1, { value: 2 } as never),
      '`options` has no key `value`',
    ],
  ])('throws a TypeError for %s, and sends nothing', (_, call, message) => {
    writer.create(output(), (book) => {
      expect(thrown(() => call(book))).toEqual(['TypeError', message]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });
});

describe('styleCell', () => {
  it('sends a cell op with the style and no value', () => {
    const result = writer.open(MERGED, output(), (book) => {
      book.style('Head', { font: { bold: true } });
      book.styleCell('Sheet1', 'A2', 'Head');
      book.styleCell('Sheet1', 'B2', 'Head', { replaceFormat: true });
      book.styleCell('Sheet1', 'C2', 'Head', { replaceFormat: null });
    });
    expect(spy.sent()).toBe(
      lines(
        'open',
        '{"op":"style","name":"Head","font":{"bold":true}}',
        '{"op":"cell","sheet":"Sheet1","at":"A2","style":"Head"}',
        '{"op":"cell","sheet":"Sheet1","at":"B2","style":"Head","replaceFormat":true}',
        '{"op":"cell","sheet":"Sheet1","at":"C2","style":"Head"}',
      ),
    );
    expect(result).toStrictEqual(
      saved([new WriteOutputSheet('Sheet1', false, null, null, null)], 5, 1),
    );
  });

  it.each([null, undefined])('throws a TypeError for a style that is %s', (style) => {
    writer.create(output(), (book) => {
      expect(thrown(() => book.styleCell('S', 'A1', style as never))).toEqual([
        'TypeError',
        `\`style\` is ${style}: \`styleCell\` takes the name of a style`,
      ]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });
});

describe('the methods for the shape of a sheet', () => {
  it('send one line each for a sheet the session added', () => {
    const result = writer.create(output(), (book) => {
      book.addSheet('S');
      book.merge('S', 'A1:B2');
      book.merge('S', 'C1:D2', { clearValues: null });
      book.columnWidth('S', 'A:B', 20);
      book.freezePanes('S');
      book.freezePanes('S', { rows: 1, columns: null });
      book.freezePanes('S', { rows: undefined, columns: 2 });
      book.protectSheet('S');
      book.protectSheet('S', {});
      book.protectSheet('S', {
        password: 'secret',
        salt: 'AAAAAAAAAAAAAAAAAAAAAA==',
        spinCount: 1,
        allow: { formatCells: true, sort: undefined },
      });
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        '{"op":"addSheet","name":"S"}',
        '{"op":"merge","sheet":"S","range":"A1:B2"}',
        '{"op":"merge","sheet":"S","range":"C1:D2"}',
        '{"op":"columnWidth","sheet":"S","columns":"A:B","width":20}',
        '{"op":"freezePanes","sheet":"S"}',
        '{"op":"freezePanes","sheet":"S","rows":1}',
        '{"op":"freezePanes","sheet":"S","columns":2}',
        '{"op":"protectSheet","sheet":"S"}',
        '{"op":"protectSheet","sheet":"S"}',
        '{"op":"protectSheet","sheet":"S","password":"secret",' +
          '"salt":"AAAAAAAAAAAAAAAAAAAAAA==","spinCount":1,"allow":{"formatCells":true}}',
      ),
    );
    expect(result).toStrictEqual(saved([new WriteOutputSheet('S', true, null, null, null)]));
  });

  it('send one line each for a sheet the workbook had', () => {
    const result = writer.open(MERGED, output(), (book) => {
      book.unmerge('Sheet1', 'A1:C1');
      book.merge('Sheet1', 'A1:B1', { clearValues: true });
      book.columnWidth('Sheet1', 'C', null);
      book.rowHeight('Sheet1', 4, null);
      book.rowHeight('Sheet1', 1, 30);
      book.unprotectSheet('Sheet1');
    });
    expect(spy.sent()).toBe(
      lines(
        'open',
        '{"op":"unmerge","sheet":"Sheet1","range":"A1:C1"}',
        '{"op":"merge","sheet":"Sheet1","range":"A1:B1","clearValues":true}',
        '{"op":"columnWidth","sheet":"Sheet1","columns":"C","width":null}',
        '{"op":"rowHeight","sheet":"Sheet1","row":4,"height":null}',
        '{"op":"rowHeight","sheet":"Sheet1","row":1,"height":30}',
        '{"op":"unprotectSheet","sheet":"Sheet1"}',
      ),
    );
    expect(result).toStrictEqual(
      saved([new WriteOutputSheet('Sheet1', false, null, null, null)], 4),
    );
  });

  const missing = undefined as never;

  it.each<[string, (book: WriteSession) => void, string]>([
    ['merge with no range', (book) => book.merge('S', missing), 'range'],
    ['unmerge with no sheet', (book) => book.unmerge(missing, 'A1:B1'), 'sheet'],
    ['columnWidth with no columns', (book) => book.columnWidth('S', missing, 1), 'columns'],
    ['columnWidth with no width', (book) => book.columnWidth('S', 'B', missing), 'width'],
    ['rowHeight with no row', (book) => book.rowHeight('S', missing, 1), 'row'],
    ['rowHeight with no height', (book) => book.rowHeight('S', 1, missing), 'height'],
    ['freezePanes with no sheet', (book) => book.freezePanes(missing), 'sheet'],
    ['protectSheet with no sheet', (book) => book.protectSheet(missing), 'sheet'],
    ['unprotectSheet with no sheet', (book) => book.unprotectSheet(missing), 'sheet'],
    ['styleCell with no sheet', (book) => book.styleCell(missing, 'A1', 'a'), 'sheet'],
  ])('throw a TypeError for %s', (_, call, key) => {
    writer.create(output(), (book) => {
      expect(thrown(() => call(book))).toEqual([
        'TypeError',
        `the value at "/${key}" is undefined, which is no JSON value`,
      ]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });

  it.each<[string, (book: WriteSession) => void, string]>([
    ['merge', (book) => book.merge('S', 'A1:B1', { clear: true } as never), 'clear'],
    ['freezePanes', (book) => book.freezePanes('S', { row: 1 } as never), 'row'],
    ['protectSheet', (book) => book.protectSheet('S', { spin_count: 1 } as never), 'spin_count'],
    ['styleCell', (book) => book.styleCell('S', 'A1', 'a', { value: 1 } as never), 'value'],
  ])('throw a TypeError for an option that %s does not have', (_, call, key) => {
    writer.create(output(), (book) => {
      expect(thrown(() => call(book))).toEqual(['TypeError', `\`options\` has no key \`${key}\``]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });

  it('throw a RangeError for a width that is NaN', () => {
    writer.create(output(), (book) => {
      expect(thrown(() => book.columnWidth('S', 'B', Number.NaN))).toEqual([
        'RangeError',
        'the value at "/width" is NaN, which JSON has no number for',
      ]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });
});
