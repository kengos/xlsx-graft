/**
 * The methods of a write session for the ops that write the content of one
 * sheet. Not exported from the package.
 */

import * as cellOp from './cellOp.js';
import * as opLine from './opLine.js';
import type { OpSender } from './opSender.js';
import * as optionKeys from './optionKeys.js';
import { PROTECT_KEYS, type ProtectOptions } from './protectOptions.js';
import { WorkbookOps } from './workbookOps.js';
import type { CellValue, WriteRow } from './writeValues.js';

type ColumnType = 'auto' | 'string' | 'number' | 'bool' | 'date' | 'time' | 'datetime' | 'duration';

export interface RowsOptions {
  columns?:
    | readonly { type?: ColumnType | undefined; style?: string | undefined }[]
    | null
    | undefined;
}

interface ReplaceFormat {
  replaceFormat?: boolean | null | undefined;
}

/**
 * The methods of a {@link WriteSession} for the content of a sheet. Each is
 * the op of the same name (`styleCell` writes the op `cell`), which the
 * engine's reference page `write-ops-content` describes; `sheet` names the
 * sheet. Some ops apply only to a sheet the session added, or only to one the
 * workbook had: the engine refuses the op for the other kind.
 *
 * What holds for every method of this class is described on
 * {@link WriteSession}.
 */
export class ContentOps extends WorkbookOps {
  readonly #ops: OpSender;

  constructor(ops: OpSender) {
    super(ops);
    this.#ops = ops;
  }

  /**
   * Writes rows to a sheet the session added. A row is an array of cells from
   * column A, or an object with `cells` and, if wanted, its `row` number and
   * `height`. `columns` declares the type and the style of the columns from A.
   * The reference page `rows-json` says how a value is read.
   *
   * `rows` is read one row at a time, and the rows are sent as one or more ops,
   * each once it is complete, so the memory used does not grow with the number
   * of rows. A row that leaves out `row` follows the row before it, also when
   * that row was sent in an earlier op. Once the engine has stopped the
   * session, `rows` is not read, and when the engine stops at an op of this
   * call, no more rows are read and the iterator of `rows` is closed.
   *
   * When reading `rows` throws, or a row or a cell in it is refused with an
   * exception, and `build` catches the exception and goes on, the rows of the
   * ops already sent are saved. {@link AsyncWriteSession} describes what differs
   * for an async iterable. An op that the iterator of `rows` writes on the same
   * session is written after the rows already sent and before the rows not yet
   * sent.
   *
   * Throws a TypeError for `rows` that are not an iterable or `null` (a string
   * and, on a synchronous session, an async iterable included), for an element
   * of `rows` that is neither an array nor a plain object, for the `cells` of a
   * row object that are not an array or `null`, and for a value no cell takes,
   * and what reading `rows` throws.
   */
  rows(sheet: string, rows: Iterable<WriteRow>, options?: RowsOptions): void {
    this.#ops.sendRows('rows', sheet, rows, options);
  }

  /**
   * Writes rows after the last row of a sheet the workbook had. The arguments
   * are those of {@link ContentOps.rows}.
   */
  appendRows(sheet: string, rows: Iterable<WriteRow>, options?: RowsOptions): void {
    this.#ops.sendRows('appendRows', sheet, rows, options);
  }

  /**
   * Writes rows in place of the rows of a sheet the workbook had. The arguments
   * are those of {@link ContentOps.rows}.
   */
  replaceRows(sheet: string, rows: Iterable<WriteRow>, options?: RowsOptions): void {
    this.#ops.sendRows('replaceRows', sheet, rows, options);
  }

  /**
   * Writes `value` to the cell `at`, such as `'B3'`, in the style `style` if
   * given. `null` empties a cell of a sheet the workbook had; to write a style
   * and keep the value, call {@link ContentOps.styleCell}. `replaceFormat:
   * true` gives the cell the format of the style alone. A `replaceFormat` of
   * the options that is not `null` or `undefined`, `false` too, is sent in
   * place of the `replaceFormat` of a cell object. The reference page
   * `rows-json` says what a tagged cell may hold.
   *
   * Throws a TypeError for a `value` that is `undefined` or that no cell takes,
   * for a cell object with the key `op`, `sheet` or `at`, and for a style given
   * both in a cell object and in the options.
   */
  cell(
    sheet: string,
    at: string,
    value: CellValue,
    options?: { style?: string | null | undefined } & ReplaceFormat,
  ): void {
    this.#ops.send(() => cellOp.cell(sheet, at, value, options, this.#ops.zone));
  }

  /**
   * Writes the style `style` to the cell `at` and keeps the cell's value.
   * `replaceFormat: true` gives the cell the format of the style alone, in
   * place of its own.
   *
   * Throws a TypeError for a `style` that is `null` or `undefined`.
   */
  styleCell(sheet: string, at: string, style: string, options?: ReplaceFormat): void {
    this.#ops.send(() => cellOp.style(sheet, at, style, options));
  }

  /**
   * Merges the cells of `range`, such as `'A1:B2'`. `clearValues: true` clears
   * the values of the cells other than the top-left one.
   */
  merge(
    sheet: string,
    range: string,
    options?: { clearValues?: boolean | null | undefined },
  ): void {
    this.#ops.send(() =>
      opLine.text('merge', { sheet, range }, optionKeys.read(options, ['clearValues'])),
    );
  }

  /** Removes the merge of `range` of a sheet the workbook had. */
  unmerge(sheet: string, range: string): void {
    this.#ops.send(() => opLine.text('unmerge', { sheet, range }));
  }

  /**
   * Gives the columns `columns`, such as `'B'` or `'B:D'`, the width `width` in
   * characters. `null` removes the width they have, on a sheet the workbook had.
   */
  columnWidth(sheet: string, columns: string, width: number | null): void {
    this.#ops.send(() => opLine.text('columnWidth', { sheet, columns, width }));
  }

  /**
   * Gives the row `row` of a sheet the workbook had the height `height` in
   * points; `null` removes the height. A row of a sheet the session added takes
   * its height from the `height` of the row given to {@link ContentOps.rows}.
   */
  rowHeight(sheet: string, row: number, height: number | null): void {
    this.#ops.send(() => opLine.text('rowHeight', { sheet, row, height }));
  }

  /** Freezes the first `rows` rows and `columns` columns; 0, or left out, freezes none. */
  freezePanes(
    sheet: string,
    options?: { rows?: number | null | undefined; columns?: number | null | undefined },
  ): void {
    this.#ops.send(() =>
      opLine.text('freezePanes', { sheet }, optionKeys.read(options, ['rows', 'columns'])),
    );
  }

  /**
   * Protects the sheet; a later call replaces the protection. Without a
   * `password` the sheet is protected with none, so the protection can be
   * removed without one. `allow` says which operations the protected sheet
   * allows.
   */
  protectSheet(sheet: string, options?: ProtectOptions): void {
    this.#ops.send(() =>
      opLine.text('protectSheet', { sheet }, optionKeys.read(options, PROTECT_KEYS)),
    );
  }

  /** Removes the protection of a sheet the workbook had. */
  unprotectSheet(sheet: string): void {
    this.#ops.send(() => opLine.text('unprotectSheet', { sheet }));
  }
}
