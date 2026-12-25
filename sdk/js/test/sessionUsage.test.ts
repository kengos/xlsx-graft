/** The op methods of a write session as a caller writes them, with the public names alone. */

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  type AsyncWriteSession,
  CalendarDate,
  Cell,
  type ProtectOptions,
  type StyleFormat,
  type WriteRow,
  Writer,
  type WriteSession,
  XlsxReader,
} from '../src/index.js';
import { fixture } from './support/engine.js';

const writer = new Writer();

const HEAD = {
  font: { bold: true },
  fill: { pattern: 'solid', foreground: '#DDEBF7' },
} satisfies StyleFormat;

const LOCKED = {
  password: 'secret',
  allow: { formatColumns: true, sort: true },
} satisfies ProtectOptions;

interface Order {
  item: string;
  count: number;
  note?: string;
}

const ORDERS: Order[] = [
  { item: 'tea', count: 3, note: 'green' },
  { item: 'coffee', count: 5 },
];

/** Writes two sheets with the methods of a session for a sheet it added. */
function fill(book: WriteSession): void {
  book.addSheet('Sales');
  book.addSheet('Notes');
  book.addSheet('Scratch', { position: 1 });
  book.renameSheet('Scratch', 'Old');
  book.moveSheet('Old', 3);
  book.setSheetState('Notes', 'hidden');
  book.activateSheet('Sales');
  book.deleteSheet('Old');
  book.style('Head', HEAD);
  book.style('Day', { numberFormat: 'yyyy-mm-dd' });
  if (book.stopped) return;
  book.rows('Sales', [[Cell.string('Item', { style: 'Head' }), 'Count', 'Note']]);
  book.rows(
    'Sales',
    ORDERS.map((order) => [order.item, order.count, order.note ?? null]),
  );
  book.cell('Sales', 'A4', 'Total');
  book.cell('Sales', 'B4', Cell.formula('SUM(B2:B3)', { result: 8 }));
  book.cell('Sales', 'C4', new CalendarDate(2026, 12, 25), { style: 'Day' });
  book.styleCell('Sales', 'D4', 'Head');
  book.merge('Sales', 'A5:B5');
  book.columnWidth('Sales', 'A:C', 14);
  book.freezePanes('Sales', { rows: 1 });
  book.protectSheet('Sales', LOCKED);
  book.setDefinedName('Counts', 'Sales!$B$2:$B$3');
  book.setDefinedName('Local', 'Sales!$A$1', { scope: 'Sales' });
  book.removeDefinedName('Local', { scope: 'Sales' });
}

/** Writes with the methods for a sheet the workbook had, from the rows read of another. */
function edit(book: WriteSession, rows: Iterable<WriteRow>): void {
  book.style('Head', HEAD);
  book.appendRows('Sales', rows, { columns: [{ type: 'string' }, { type: 'number' }] });
  book.unmerge('Sales', 'A5:B5');
  book.rowHeight('Sales', 1, 30);
  book.columnWidth('Sales', 'C', null);
  book.cell('Sales', 'A1', null);
  book.cell('Sales', 'B1', 'Number', { style: 'Head', replaceFormat: true });
  book.styleCell('Sales', 'C1', 'Head', { replaceFormat: true });
  book.unprotectSheet('Sales');
  book.replaceRows('Notes', [{ row: 2, height: 20, cells: ['replaced'] }]);
}

function* more(): Generator<WriteRow> {
  yield ['cocoa', 1];
}

interface Delivery {
  item: string;
  count: number;
  day: CalendarDate;
}

/** `count` deliveries, enough of them to be sent in more than one op. */
function deliveries(count: number): Delivery[] {
  return Array.from({ length: count }, (_, index) => ({
    item: `item ${index}`,
    count: index,
    day: new CalendarDate(2026, 12, 25),
  }));
}

/** Writes one row for each of `records`, making each row when it is asked for. */
function deliver(book: WriteSession, records: readonly Delivery[]): void {
  function* rows(): Generator<WriteRow> {
    for (const { item, count, day } of records) {
      yield [item, count, day];
    }
  }
  book.addSheet('Deliveries');
  book.style('Day', { numberFormat: 'yyyy-mm-dd' });
  book.rows('Deliveries', rows(), { columns: [{}, {}, { style: 'Day' }] });
}

/** The values of each row of each sheet of the workbook `data`. */
function read(data: Uint8Array): unknown {
  return XlsxReader.openBytes(data, (book) =>
    book.sheets().map((sheet) => ({
      name: sheet.name,
      state: sheet.state,
      rows: [...book.sheet(sheet.name).rows()].map((row) => [row.number, row.values]),
    })),
  ).value;
}

/** The rows read of the sheet `Sales` of `data`, to give a row method as they are. */
function valuesOf(data: Uint8Array): WriteRow[] {
  const found = XlsxReader.openBytes(data, (book) =>
    [...book.sheet('Sales').rows()].slice(1, 3).map((row) => row.values),
  );
  return found.value ?? [];
}

const created = [
  {
    name: 'Sales',
    state: 'visible',
    rows: [
      [1, ['Item', 'Count', 'Note']],
      [2, ['tea', 3, 'green']],
      [3, ['coffee', 5]],
      [4, ['Total', 8, new CalendarDate(2026, 12, 25), null]],
    ],
  },
  { name: 'Notes', state: 'hidden', rows: [] },
];

const edited = [
  {
    name: 'Sales',
    state: 'visible',
    rows: [
      [1, [null, 'Number', 'Note']],
      [2, ['tea', 3, 'green']],
      [3, ['coffee', 5]],
      [4, ['Total', 8, new CalendarDate(2026, 12, 25), null]],
      [5, ['tea', 3, 'green']],
      [6, ['coffee', 5]],
      [7, ['cocoa', 1]],
    ],
  },
  { name: 'Notes', state: 'hidden', rows: [[2, ['replaced']]] },
];

describe('a caller of the op methods', () => {
  it('creates a workbook, edits it and reads both back', () => {
    const made = writer.createBytes(fill);
    expect([made.success, made.diagnostics]).toEqual([true, []]);
    const first = made.value?.workbook as Uint8Array;
    expect(read(first)).toStrictEqual(created);
    const changed = writer.openBytes(first, (book) => {
      edit(book, valuesOf(first));
      book.appendRows('Sales', more());
    });
    expect([changed.success, changed.diagnostics]).toEqual([true, []]);
    expect(read(changed.value?.workbook as Uint8Array)).toStrictEqual(edited);
  });

  it('creates and edits a workbook in an async build', async () => {
    const made = await writer.createBytesAsync(async (book: AsyncWriteSession) => {
      await Promise.resolve();
      fill(book);
    });
    const first = made.value?.workbook as Uint8Array;
    const changed = await writer.openBytesAsync(first, async (book) => {
      const rows = await Promise.resolve(valuesOf(first));
      edit(book, rows);
      book.appendRows('Sales', more());
    });
    expect([made.success, changed.success, changed.diagnostics]).toEqual([true, true, []]);
    expect(read(changed.value?.workbook as Uint8Array)).toStrictEqual(edited);
  });

  it('writes rows made from records, and finds the record of a row the engine refuses', () => {
    const records = deliveries(5_000);
    const made = writer.createBytes((book) => deliver(book, records));
    expect([made.success, made.diagnostics]).toEqual([true, []]);
    const saved = XlsxReader.openBytes(made.value?.workbook ?? new Uint8Array(), (book) =>
      [...book.sheet('Deliveries').rows()].map((row) => row.values),
    ).value;
    expect(saved).toStrictEqual(records.map(({ item, count, day }) => [item, count, day]));

    // The engine takes no date before 1900.
    const wrong = { item: 'item 3000', count: 3000, day: new CalendarDate(1800, 1, 1) };
    records[3000] = wrong;
    const result = writer.createBytes((book) => deliver(book, records));
    const stop = result.value?.stop;
    const refused = stop?.item == null ? undefined : records[stop.item];
    expect([result.success, stop?.call, stop?.item]).toEqual([false, 2, 3000]);
    expect(refused).toBe(wrong);
    // Line 4 holds the first op of the rows, so the row refused is in a later one.
    expect(result.diagnostics[0]?.location.line).toBeGreaterThan(4);
  });

  it('writes a Date in a row in the style of its column', () => {
    const made = writer.createBytes({ timezone: 'Asia/Tokyo' }, (book) => {
      book.addSheet('Days');
      book.style('Day', { numberFormat: 'yyyy-mm-dd' });
      book.rows('Days', [[new Date('2026-12-24T15:00:00Z')]], { columns: [{ style: 'Day' }] });
    });
    expect([made.success, made.diagnostics]).toEqual([true, []]);
    expect(read(made.value?.workbook as Uint8Array)).toStrictEqual([
      { name: 'Days', state: 'visible', rows: [[1, [new CalendarDate(2026, 12, 25)]]] },
    ]);
  });

  it('edits a workbook from a fixture', () => {
    const result = writer.openBytes(readFileSync(fixture('merged.xlsx')), (book) => {
      book.unmerge('Sheet1', 'A3:A5');
      book.merge('Sheet1', 'B8:C8', { clearValues: true });
    });
    expect([result.success, result.diagnostics]).toEqual([true, []]);
  });

  it('gets a type error for a mistake in a call', () => {
    // Never called: the calls exist for the type check alone.
    const mistakes = (book: WriteSession, async: AsyncIterable<WriteRow>): void => {
      // @ts-expect-error: a row has no undefined cell.
      book.rows('S', [[undefined]]);
      // @ts-expect-error: a state that is none of the three.
      book.setSheetState('S', 'very_hidden');
      // @ts-expect-error: an option is camelCase.
      book.protectSheet('S', { spin_count: 1 });
      // @ts-expect-error: a key of a group is camelCase.
      book.style('a', { font: { vertical_align: 'baseline' } });
      // @ts-expect-error: `columnWidth` takes a width, or null.
      book.columnWidth('S', 'A');
      // @ts-expect-error: `styleCell` takes a style.
      book.styleCell('S', 'A1');
      // @ts-expect-error: `cell` takes a value.
      book.cell('S', 'A1');
      // @ts-expect-error: the rows are not an async iterable.
      book.rows('S', async);
      // @ts-expect-error: a string is no rows.
      book.rows('S', 'abc');
    };
    expect(typeof mistakes).toBe('function');
  });
});
