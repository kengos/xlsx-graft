/**
 * Gives each call of an op method its number and hands the line it makes to
 * the handle of the session. Not exported from the package.
 */

import * as rowsOp from './rowsOp.js';
import type { WriteHandle } from './writeHandle.js';
import type { Zone } from './zone.js';

export class OpSender {
  readonly #handle: WriteHandle;
  readonly #asyncRows: string;
  /** The zone in which a `Date` of a cell is written. */
  readonly zone: Zone;

  /** `asyncRows` ends the message that refuses an async iterable of rows. */
  constructor(handle: WriteHandle, zone: Zone, asyncRows: string) {
    this.#handle = handle;
    this.zone = zone;
    this.#asyncRows = asyncRows;
  }

  /** As {@link WriteHandle.stopped}: the lines held are sent first. */
  get stopped(): boolean {
    return this.#handle.stopped;
  }

  /**
   * Sends the line `make` returns as the op of one call. The call is counted
   * also when `make` throws.
   *
   * Throws as {@link WriteHandle.nextNumber} and `make` do.
   */
  send(make: () => string): void {
    const number = this.#handle.nextNumber();
    this.#handle.line(make(), number);
  }

  /**
   * Sends the rows of one call of a row method as the line of the op `op`. The
   * arguments are checked also once the engine has stopped the session, but
   * the rows are then not read. The lines held are sent before the rows are
   * read, to learn whether the engine has stopped the session.
   *
   * Throws as {@link OpSender.send} and the functions of {@link rowsOp} do.
   */
  sendRows(op: string, sheet: unknown, rows: unknown, options: unknown): void {
    const number = this.#handle.nextNumber();
    const head = rowsOp.head(op, sheet, options);
    rowsOp.checkRows(rows, this.#asyncRows);
    if (this.#handle.stopped) {
      return;
    }
    this.#handle.line(rowsOp.line(head, rows, this.zone), number);
  }
}
