/**
 * Gives each call of an op method its number and hands the line or lines it makes to
 * the handle of the session. Not exported from the package.
 */

import * as rowsOp from './rowsOp.js';
import { type RowsLine, RowsOpLines } from './rowsOpLines.js';
import type { WriteHandle } from './writeHandle.js';
import type { Zone } from './zone.js';

export class OpSender {
  protected readonly handle: WriteHandle;
  readonly #asyncRows: string;
  protected readonly lineBytes: number;
  /** The zone in which a `Date` of a cell is written. */
  readonly zone: Zone;

  /**
   * `asyncRows` ends the message that refuses an async iterable of rows, and
   * `lineBytes` is the most bytes of an op line of more than one row.
   */
  constructor(handle: WriteHandle, zone: Zone, asyncRows: string, lineBytes: number) {
    this.handle = handle;
    this.zone = zone;
    this.#asyncRows = asyncRows;
    this.lineBytes = lineBytes;
  }

  /** As {@link WriteHandle.stopped}: the lines held are sent first. */
  get stopped(): boolean {
    return this.handle.stopped;
  }

  /**
   * Sends the line `make` returns as the op of one call. The call is counted
   * also when `make` throws.
   *
   * Throws as {@link WriteHandle.nextNumber} and `make` do.
   */
  send(make: () => string): void {
    const number = this.nextNumber();
    this.handle.line(make(), number);
  }

  /**
   * Sends the rows of one call of a row method as the lines of one or more ops
   * `op`, each line once it is complete. The arguments are checked also once
   * the engine has stopped the session, but the rows are then not read. The
   * lines held are sent before the rows are read, to learn whether the engine
   * has stopped the session, and no more rows are read once it has.
   *
   * Throws as {@link OpSender.send}, the functions of {@link rowsOp} and
   * {@link RowsOpLines.add} do, and what reading `rows` throws.
   */
  sendRows(op: string, sheet: unknown, rows: unknown, options: unknown): void {
    const number = this.nextNumber();
    const head = rowsOp.head(op, sheet, options);
    rowsOp.checkRows(rows, this.#asyncRows);
    if (this.handle.stopped) {
      return;
    }
    if (rows === null) {
      this.sendLine(rowsOp.nullRows(head), number);
      return;
    }
    const lines = new RowsOpLines(head, this.zone, this.lineBytes);
    // Leaving the loop by `return` or by an exception of its body closes the
    // iterator of the rows.
    for (const row of rows) {
      const line = lines.add(row);
      if (line !== null && this.sendLine(line, number)) {
        return;
      }
    }
    this.sendLine(lines.end(), number);
  }

  /** The number of this call, as {@link WriteHandle.nextNumber} gives it. */
  protected nextNumber(): number {
    return this.handle.nextNumber();
  }

  /** Sends `line` of the call `number`. True when the engine has stopped the session. */
  protected sendLine({ json, firstItem }: RowsLine, number: number): boolean {
    this.handle.line(json, number, firstItem);
    return this.handle.stopped;
  }
}
