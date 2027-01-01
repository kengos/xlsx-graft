/**
 * The methods of a write session for tables, filters, links and notes, from
 * `Writer` over the real engine: the lines sent, the parts of the workbook
 * saved and the result of a call the engine refuses.
 */

import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  type HyperlinkOptions,
  type TableOptions,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { parts } from './support/parts.js';
import { lines, output } from './support/session.js';
import { thrown } from './support/thrown.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const writer = new Writer();
let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
});

describe('the line a table, filter, link or note method sends', () => {
  const none = null as never;
  const table = (members: string): string =>
    `{"op":"addTable","sheet":"S","name":"T","at":"A1","columns":["a"]${members}}`;
  const link = (members: string): string => `{"op":"hyperlink","sheet":"S",${members}}`;
  const note = '{"op":"note","sheet":"S","at":"B2","text":"a\\nb"';

  it.each<[string, (book: WriteSession) => void, string]>([
    [
      'a filter',
      (book) => book.autoFilter('S', 'A1:B4'),
      '{"op":"autoFilter","sheet":"S","range":"A1:B4"}',
    ],
    [
      'no filter',
      (book) => book.autoFilter('S', null),
      '{"op":"autoFilter","sheet":"S","range":null}',
    ],
    [
      'a table',
      (book) => book.addTable('S', 'Sales', 'A1', ['Item', 'Amount']),
      '{"op":"addTable","sheet":"S","name":"Sales","at":"A1","columns":["Item","Amount"]}',
    ],
    [
      'a table with every option',
      (book) =>
        book.addTable('S', 'T', 'A1', ['a'], {
          lastRow: 4,
          tableStyle: 'none',
          filterButtons: false,
        }),
      table(',"lastRow":4,"tableStyle":"none","filterButtons":false'),
    ],
    [
      'a table with options that are null',
      (book) =>
        book.addTable('S', 'T', 'A1', ['a'], {
          lastRow: null,
          tableStyle: null,
          filterButtons: null,
        }),
      table(''),
    ],
    [
      'a table with options that are undefined',
      (book) =>
        book.addTable('S', 'T', 'A1', ['a'], {
          lastRow: undefined,
          tableStyle: undefined,
          filterButtons: undefined,
        }),
      table(''),
    ],
    [
      'a table with options that are zero, empty or false',
      (book) =>
        book.addTable('S', 'T', 'A1', ['a'], { lastRow: 0, tableStyle: '', filterButtons: false }),
      table(',"lastRow":0,"tableStyle":"","filterButtons":false'),
    ],
    [
      'a link with options that are empty',
      (book) => book.hyperlink('S', 'A1', { url: '', definedName: '', tooltip: '' }),
      link('"range":"A1","url":"","definedName":"","tooltip":""'),
    ],
    [
      'a link to a target with a key that is not known',
      (book) => book.hyperlink('S', 'A2', { target: { sheet: 'My Data', a_b: 1 } as never }),
      link('"range":"A2","target":{"sheet":"My Data","a_b":1}'),
    ],
    [
      'a note with an author that is empty',
      (book) => book.note('S', 'B2', 'a\nb', { author: '' }),
      `${note},"author":""}`,
    ],
    [
      'a link to a URL',
      (book) => book.hyperlink('S', 'A1', { url: 'https://example.com/', tooltip: 't' }),
      link('"range":"A1","url":"https://example.com/","tooltip":"t"'),
    ],
    [
      'a link to cells',
      (book) => book.hyperlink('S', 'A2:B2', { target: { sheet: 'My Data', range: 'B2' } }),
      link('"range":"A2:B2","target":{"sheet":"My Data","range":"B2"}'),
    ],
    [
      'a link to a sheet, its range undefined',
      (book) => book.hyperlink('S', 'A2', { target: { sheet: 'My Data', range: undefined } }),
      link('"range":"A2","target":{"sheet":"My Data"}'),
    ],
    [
      'a link to a defined name',
      (book) => book.hyperlink('S', 'A3', { definedName: 'Total' }),
      link('"range":"A3","definedName":"Total"'),
    ],
    [
      'a link with options that are null',
      (book) =>
        book.hyperlink('S', 'A1', {
          url: 'https://example.com/',
          target: null,
          definedName: null,
          tooltip: null,
        }),
      link('"range":"A1","url":"https://example.com/"'),
    ],
    [
      'a note',
      (book) => book.note('S', 'B2', 'a\nb', { author: 'Kim' }),
      `${note},"author":"Kim"}`,
    ],
    ['a note with no options', (book) => book.note('S', 'B2', 'a\nb'), `${note}}`],
    [
      'a note with an author that is null',
      (book) => book.note('S', 'B2', 'a\nb', { author: null }),
      `${note}}`,
    ],
    [
      'autoFilter, a sheet that is null',
      (book) => book.autoFilter(none, null),
      '{"op":"autoFilter","sheet":null,"range":null}',
    ],
    [
      'addTable, every required argument null',
      (book) => book.addTable(none, none, none, none),
      '{"op":"addTable","sheet":null,"name":null,"at":null,"columns":null}',
    ],
    [
      'hyperlink, every required argument null',
      (book) => book.hyperlink(none, none, {}),
      '{"op":"hyperlink","sheet":null,"range":null}',
    ],
    [
      'note, every required argument null',
      (book) => book.note(none, none, none),
      '{"op":"note","sheet":null,"at":null,"text":null}',
    ],
  ])('is the op of %s', (_, call, sent) => {
    writer.createBytes((book) => {
      book.addSheet('S');
      book.addSheet('My Data');
      book.setDefinedName('Total', 'S!$A$1');
      call(book);
    });
    expect(spy.sent()).toBe(
      lines(
        'create',
        '{"op":"addSheet","name":"S"}',
        '{"op":"addSheet","name":"My Data"}',
        '{"op":"setDefinedName","name":"Total","formula":"S!$A$1"}',
        sent,
      ),
    );
  });

  const missing = undefined as never;

  it.each<[string, (book: WriteSession) => void, string]>([
    ['autoFilter with no range', (book) => book.autoFilter('S', missing), 'range'],
    ['addTable with no name', (book) => book.addTable('S', missing, 'A1', ['a']), 'name'],
    ['addTable with no cell', (book) => book.addTable('S', 'T', missing, ['a']), 'at'],
    ['addTable with no columns', (book) => book.addTable('S', 'T', 'A1', missing), 'columns'],
    ['hyperlink with no range', (book) => book.hyperlink('S', missing, {}), 'range'],
    ['note with no cell', (book) => book.note('S', missing, 'a'), 'at'],
    ['note with no text', (book) => book.note('S', 'A1', missing), 'text'],
  ])('is not sent by %s, which throws a TypeError', (_, call, key) => {
    writer.create(output(), (book) => {
      expect(thrown(() => call(book))).toEqual([
        'TypeError',
        `the value at "/${key}" is undefined, which is no JSON value`,
      ]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });

  it.each<[string, (book: WriteSession) => void, string]>([
    [
      'addTable',
      (book) => book.addTable('S', 'T', 'A1', ['a'], { last_row: 2 } as never),
      'last_row',
    ],
    ['hyperlink', (book) => book.hyperlink('S', 'A1', { link: 'x' } as never), 'link'],
    ['note', (book) => book.note('S', 'A1', 'a', { by: 'Kim' } as never), 'by'],
  ])('is not sent by %s with an option it does not have', (_, call, key) => {
    writer.create(output(), (book) => {
      expect(thrown(() => call(book))).toEqual(['TypeError', `\`options\` has no key \`${key}\``]);
    });
    expect(spy.sent()).toBe(lines('create'));
  });
});

describe('a workbook with a table, a filter, a link and a note', () => {
  const options: TableOptions = { tableStyle: 'none' };
  const url: HyperlinkOptions = { url: 'https://example.com/guide' };

  const build = (book: WriteSession): void => {
    book.addSheet('S');
    book.addSheet('My Data');
    book.setDefinedName('Total', "'My Data'!$B$2");
    book.addTable('S', 'Sales', 'A1', ['Item', 'Amount'], options);
    book.rows('S', [['tea', 3]]);
    book.hyperlink('S', 'A2', url);
    book.hyperlink('S', 'D3:E3', { target: { sheet: 'My Data', range: 'B2' } });
    book.hyperlink('S', 'D4', { definedName: 'Total' });
    book.note('S', 'B2', 'Check', { author: 'Kim' });
    book.addSheet('F');
    book.rows('F', [
      ['a', 'b'],
      [1, 2],
    ]);
    book.autoFilter('F', 'A1:B2');
  };

  it('has their parts, and the filter is removed by null', () => {
    const made = writer.createBytes(build);
    expect([made.success, made.diagnostics]).toEqual([true, []]);
    const saved = made.value?.workbook as Uint8Array;
    const found = parts(saved);
    expect(found.get('xl/tables/table1.xml')).toContain('name="Sales"');
    expect(found.get('xl/comments1.xml')).toContain('Check');
    expect(found.get('xl/comments1.xml')).toContain('Kim');
    expect(found.get('xl/tables/table1.xml')).not.toContain('<tableStyleInfo');
    expect(found.get('xl/worksheets/sheet2.xml')).toContain('<hyperlink ref="A2"');
    expect(found.get('xl/worksheets/sheet2.xml')).toContain(
      '<hyperlink ref="D3:E3" location="\'My Data\'!B2"',
    );
    expect(found.get('xl/worksheets/sheet2.xml')).toContain('<hyperlink ref="D4" location="Total"');
    expect(found.get('xl/worksheets/_rels/sheet2.xml.rels')).toContain(
      'Target="https://example.com/guide"',
    );
    expect(found.get('xl/worksheets/sheet4.xml')).toContain('<autoFilter ref="A1:B2"');

    const edited = writer.openBytes(saved, (book) => book.autoFilter('F', null));
    expect([edited.success, edited.diagnostics]).toEqual([true, []]);
    const changed = parts(edited.value?.workbook as Uint8Array);
    expect(changed.get('xl/worksheets/sheet4.xml')).not.toContain('<autoFilter');
  });
});

describe('a call that throws', () => {
  it('counts an addTable whose columns throw as a call', () => {
    const columns = Object.defineProperty(['a'], 0, {
      get: (): string => {
        throw new Error('mine');
      },
    });
    const result = writer.createBytes((book) => {
      expect(() => book.addTable('S', 'T', 'A1', columns)).toThrow('mine');
      book.addSheet('');
    });
    expect([result.success, result.value?.stop?.call]).toEqual([false, 1]);
  });
});

describe('a call the engine refuses', () => {
  it.each<[string, (book: WriteSession) => void, string, string, string]>([
    ['a link with no destination', (book) => book.hyperlink('S', 'A1', {}), 'required', 'url', ''],
    [
      'a table with no column',
      (book) => book.addTable('S', 'T', 'A1', []),
      'out_of_range',
      '',
      '/columns',
    ],
    [
      'a table style that is not one',
      (book) => book.addTable('S', 'T', 'A1', ['a'], { tableStyle: 'None' }),
      'unknown_value',
      '',
      '/tableStyle',
    ],
  ])('stops the session at %s', (_, call, reason, hint, pointer) => {
    const result = writer.createBytes((book) => {
      book.addSheet('S');
      call(book);
    });
    const found = result.diagnostics.map(({ code, args, location }) => [
      code,
      args.reason,
      location.pointer,
    ]);
    expect(found).toEqual([['op_invalid', reason, pointer]]);
    if (hint !== '') {
      expect(result.diagnostics[0]?.args.hint).toBe(hint);
    }
    expect([result.success, result.value?.stop?.call]).toEqual([false, 1]);
  });
});
