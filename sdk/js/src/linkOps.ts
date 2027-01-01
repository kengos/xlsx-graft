/**
 * The methods of a write session for the ops of the links and the notes of a
 * sheet. Not exported from the package.
 */

import { HYPERLINK_KEYS, type HyperlinkOptions } from './hyperlinkOptions.js';
import * as opLine from './opLine.js';
import type { OpSender } from './opSender.js';
import * as optionKeys from './optionKeys.js';
import { TableOps } from './tableOps.js';

/**
 * The methods of a {@link WriteSession} for links and notes. Each is the op of
 * the same name, which the engine's reference page `write-ops-links`
 * describes; `sheet` names the sheet.
 *
 * What holds for every method of this class is described on
 * {@link WriteSession}.
 */
export class LinkOps extends TableOps {
  readonly #ops: OpSender;

  constructor(ops: OpSender) {
    super(ops);
    this.#ops = ops;
  }

  /**
   * Adds a link to the cell or the range `range`, such as `'A1'`, to one of
   * `url`, `target` or `definedName` of the options, or replaces the link of
   * the same range. A link that shares a cell with another and has not the
   * same range is refused when the workbook is saved (`hyperlink_overlap`).
   * The op writes no text and no format.
   */
  hyperlink(sheet: string, range: string, options: HyperlinkOptions): void {
    this.#ops.send(() =>
      opLine.text('hyperlink', { sheet, range }, optionKeys.read(options, HYPERLINK_KEYS)),
    );
  }

  /**
   * Gives the cell `at`, such as `'B2'`, the note `text`, by `author` if given.
   * It replaces the note of the cell.
   */
  note(
    sheet: string,
    at: string,
    text: string,
    options?: { author?: string | null | undefined },
  ): void {
    this.#ops.send(() =>
      opLine.text('note', { sheet, at, text }, optionKeys.read(options, ['author'])),
    );
  }
}
