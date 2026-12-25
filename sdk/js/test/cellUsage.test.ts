/** The cell values as a caller writes them, with the public names alone. */

import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  CalendarDate,
  Cell,
  CellError,
  type CellValue,
  type Row,
  type TaggedCell,
  TimeOfDay,
  type WriteRow,
  Writer,
  XlsxReader,
} from '../src/index.js';

interface Order {
  name: string;
  count: number;
  note?: string;
}

/**
 * A caller's own rows, typed with `WriteRow`: `rawOp` takes a row in the
 * engine's form, an object with `cells`.
 */
function orderRows(orders: readonly Order[]): WriteRow[] {
  return orders.map(({ name, count, note }) => ({
    cells: [Cell.string(name), count, note ?? null],
  }));
}

/** The values read from a sheet, given again as a row. */
function copyRow(row: Row): WriteRow {
  return row.values;
}

describe('a caller of Cell', () => {
  it('writes every kind of cell with rawOp and reads the values back', () => {
    const path = join(mkdtempSync(join(tmpdir(), 'xlsx-graft-')), 'cells.xlsx');
    const rows: WriteRow[] = [
      {
        cells: [
          Cell.string('007'),
          Cell.number(1.5),
          Cell.bool(true),
          Cell.date('2026-12-15', { style: 'Day' }),
          Cell.time('13:45:30.250', { style: 'Clock' }),
          Cell.datetime('2026-12-15T13:45:30.250', { style: 'Stamp' }),
          Cell.duration('36:15:00', { style: 'Elapsed' }),
          Cell.error('#N/A'),
          Cell.value('text'),
          Cell.value(null),
          Cell.formula('1+2', { result: 3 }),
        ],
      },
      {
        row: 3,
        height: 30,
        cells: [
          Cell.duration({ milliseconds: 129_600_250 }, { style: 'Elapsed' }),
          Cell.date('2026-12-15'),
        ],
      },
      ...orderRows([{ name: 'tea', count: 3 }]),
    ];
    const written = new Writer().create(path, (book) => {
      book.rawOp({ op: 'addSheet', name: 'Data' });
      const formats = {
        Day: 'yyyy-mm-dd',
        Clock: 'hh:mm:ss.000',
        Stamp: 'yyyy-mm-dd hh:mm:ss.000',
        Elapsed: '[h]:mm:ss.000',
      };
      for (const [name, numberFormat] of Object.entries(formats)) {
        book.rawOp({ op: 'style', name, numberFormat });
      }
      book.rawOp({ op: 'rows', sheet: 'Data', rows });
    });
    expect([written.success, written.diagnostics]).toEqual([true, []]);

    const read = XlsxReader.open(path, (book) =>
      [...book.sheet('Data').rows()].map((row) => [row.number, row.values]),
    );
    expect(read.value).toEqual([
      [
        1,
        [
          '007',
          1.5,
          true,
          new CalendarDate(2026, 12, 15),
          new TimeOfDay(13, 45, 30, 250),
          new Date('2026-12-15T13:45:30.250Z'),
          130_500_000,
          new CellError('#N/A'),
          'text',
          null,
          3,
        ],
      ],
      // 46371 is 2026-12-15 as a serial number: the cell has no date number format.
      [3, [129_600_250, 46371]],
      [4, ['tea', 3]],
    ]);
  });

  it('is told by the types about a value or a row that is refused', () => {
    // Never called: the type checker reads each line.
    const mistakes = (row: Row): unknown[] => {
      const taken: WriteRow[] = [copyRow(row)];
      // @ts-expect-error: a number of milliseconds is given as `{ milliseconds: v }`.
      const bare = Cell.duration(5);
      // @ts-expect-error: `number` takes a number.
      const text = Cell.number('1');
      // @ts-expect-error: an empty cell is null.
      const missing: WriteRow = [undefined];
      // @ts-expect-error: the keys of a tagged cell are camelCase.
      const snake: TaggedCell = { number: 1, number_format: '0' };
      // @ts-expect-error: a row that was read is given as `row.values`.
      const asRead: WriteRow = row;
      // @ts-expect-error: what Cell returns cannot be changed.
      Cell.number(1).style = 'Head';
      // @ts-expect-error: a row object has `cells`.
      const noCells: WriteRow = { row: 1 };
      const empty: CellValue = row.values[0] ?? null;
      return [taken, bare, text, missing, snake, asRead, noCells, empty];
    };
    expect(typeof mistakes).toBe('function');
  });
});
