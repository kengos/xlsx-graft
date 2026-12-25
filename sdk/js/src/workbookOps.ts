/**
 * The methods of a write session for the ops that change the sheets, the
 * defined names and the styles of the workbook. Not exported from the package.
 */

import * as opLine from './opLine.js';
import type { OpSender } from './opSender.js';
import * as optionKeys from './optionKeys.js';
import { STYLE_KEYS, type StyleFormat } from './styleFormat.js';

/**
 * The methods of a {@link WriteSession} for the workbook as a whole. Each is
 * the op of the same name, which the engine's reference page
 * `write-ops-workbook` describes. A sheet is named as the workbook names it,
 * letter case aside, and positions are counted from 1.
 *
 * What holds for every method of this class is described on
 * {@link WriteSession}.
 */
export class WorkbookOps {
  readonly #ops: OpSender;

  constructor(ops: OpSender) {
    this.#ops = ops;
  }

  /** Adds the sheet `name`, at `position` or after the last sheet. */
  addSheet(name: string, options?: { position?: number | null | undefined }): void {
    this.#ops.send(() => opLine.text('addSheet', { name }, optionKeys.read(options, ['position'])));
  }

  /** Gives the sheet `sheet` the name `name`. */
  renameSheet(sheet: string, name: string): void {
    this.#ops.send(() => opLine.text('renameSheet', { sheet, name }));
  }

  /** Deletes the sheet `sheet`. */
  deleteSheet(sheet: string): void {
    this.#ops.send(() => opLine.text('deleteSheet', { sheet }));
  }

  /** Moves the sheet `sheet` to `position`. */
  moveSheet(sheet: string, position: number): void {
    this.#ops.send(() => opLine.text('moveSheet', { sheet, position }));
  }

  /** Makes the sheet `sheet` visible, hidden or very hidden. */
  setSheetState(sheet: string, state: 'visible' | 'hidden' | 'veryHidden'): void {
    this.#ops.send(() => opLine.text('setSheetState', { sheet, state }));
  }

  /** Makes the sheet `sheet` the active sheet. */
  activateSheet(sheet: string): void {
    this.#ops.send(() => opLine.text('activateSheet', { sheet }));
  }

  /**
   * Sets the defined name `name` to `formula`, written without a leading `=`,
   * for the sheet `scope` or, when it is left out, for the workbook.
   */
  setDefinedName(
    name: string,
    formula: string,
    options?: { scope?: string | null | undefined },
  ): void {
    this.#ops.send(() =>
      opLine.text('setDefinedName', { name, formula }, optionKeys.read(options, ['scope'])),
    );
  }

  /**
   * Removes the defined name `name` of the sheet `scope` or, when it is left
   * out, of the workbook.
   */
  removeDefinedName(name: string, options?: { scope?: string | null | undefined }): void {
    this.#ops.send(() =>
      opLine.text('removeDefinedName', { name }, optionKeys.read(options, ['scope'])),
    );
  }

  /**
   * Declares the style `name` with the cell format `format`, for `cell`,
   * `styleCell` and the row methods to name. It changes nothing until it is
   * used.
   */
  style(name: string, format?: StyleFormat): void {
    this.#ops.send(() => opLine.text('style', { name }, optionKeys.read(format, STYLE_KEYS)));
  }
}
