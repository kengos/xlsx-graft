/**
 * The methods of a write session for the ops of the tables and the filter of a
 * sheet. Not exported from the package.
 */

import { ContentOps } from './contentOps.js';
import * as opLine from './opLine.js';
import type { OpSender } from './opSender.js';
import * as optionKeys from './optionKeys.js';
import { TABLE_KEYS, type TableOptions } from './tableOptions.js';

/**
 * The methods of a {@link WriteSession} for tables and filters. Each is the op
 * of the same name, which the engine's reference page `write-ops-tables`
 * describes; `sheet` names the sheet.
 *
 * What holds for every method of this class is described on
 * {@link WriteSession}.
 */
export class TableOps extends ContentOps {
  readonly #ops: OpSender;

  constructor(ops: OpSender) {
    super(ops);
    this.#ops = ops;
  }

  /**
   * Adds the table `name` with its header cell at `at`, such as `'A1'`, and the
   * names `columns` from the left, which the op writes to the header row. On a
   * sheet the session added, call it before the rows of the table. A
   * `tableStyle` of `'none'` is no style; left out, it is `TableStyleMedium2`.
   * Without `lastRow` the table ends at the last row the sheet has when the
   * workbook is saved, whatever its columns, and at least at the row below the
   * header. A `lastRow` that is given is at least the row below the header row.
   */
  addTable(
    sheet: string,
    name: string,
    at: string,
    columns: readonly string[],
    options?: TableOptions,
  ): void {
    this.#ops.send(() =>
      opLine.text('addTable', { sheet, name, at, columns }, optionKeys.read(options, TABLE_KEYS)),
    );
  }

  /**
   * Gives the sheet the filter buttons of `range`, such as `'A1:D10'`, in place
   * of the filter it has. `null` removes the filter.
   */
  autoFilter(sheet: string, range: string | null): void {
    this.#ops.send(() => opLine.text('autoFilter', { sheet, range }));
  }
}
