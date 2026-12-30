/**
 * The {@link OpSender} of an async session, which also reads the rows of an
 * async iterable. It records which row method is reading and the first one that
 * was rejected. Not exported from the package.
 */

import type { RowsOptions } from './contentOps.js';
import * as opJson from './opJson.js';
import { OpSender } from './opSender.js';
import * as quoted from './quoted.js';
import * as rowsOp from './rowsOp.js';
import { RowsOpLines } from './rowsOpLines.js';

/** A call of a row method that is reading an async iterable. */
interface RowsCall {
  readonly op: string;
  /** The sheet as a message names it. */
  readonly sheet: string;
  readonly number: number;
}

export class AsyncOpSender extends OpSender {
  // The row method whose promise is not settled; there is at most one.
  #reading: RowsCall | null = null;
  // What the first rejected row method threw, in an object so that a rejection
  // with `undefined` is told from no rejection.
  #failure: { readonly error: unknown } | null = null;

  /**
   * As {@link OpSender.nextNumber}. Throws a TypeError, after counting the
   * call, while a row method is reading its async iterable.
   */
  protected override nextNumber(): number {
    const number = super.nextNumber();
    if (this.#reading !== null) {
      const { op, sheet, number: call } = this.#reading;
      throw new TypeError(
        `\`${op}\` on the sheet ${sheet} (call ${call}) is still reading its ` +
          `async iterable, so nothing was sent for this call: await the promise \`${op}\` ` +
          'returned before the next op',
      );
    }
    return number;
  }

  /**
   * As {@link OpSender.sendRows} for the rows of an async iterable. Every
   * exception rejects the returned promise.
   *
   * A rejection is reported by the entry of the `Writer` too, so it is not an
   * unhandled one, except for a call made once the session has ended: the entry
   * cannot report that one any more.
   */
  readRows(
    op: string,
    sheet: unknown,
    rows: AsyncIterable<unknown>,
    options: RowsOptions | undefined,
  ): Promise<void> {
    const ended = this.handle.ended;
    const read = this.#read(op, sheet, rows, options);
    if (!ended) {
      read.catch(() => {});
    }
    return read;
  }

  /**
   * Checks, once the promise of `build` is fulfilled, that the rows of every
   * async iterable were written.
   *
   * Throws the {@link ClosedError} of an interrupted session, what the first
   * rejected row method threw, or a TypeError when a row method is still reading.
   */
  checkRowsRead(): void {
    this.handle.check();
    if (this.#failure !== null) {
      throw this.#failure.error;
    }
    if (this.#reading !== null) {
      const { op, sheet, number } = this.#reading;
      throw new TypeError(
        `\`build\` ended while \`${op}\` on the sheet ${sheet} (call ${number}) ` +
          'was still reading its async iterable: nothing was saved; await the promise ' +
          `\`${op}\` returns`,
      );
    }
  }

  async #read(
    op: string,
    sheet: unknown,
    rows: AsyncIterable<unknown>,
    options: RowsOptions | undefined,
  ): Promise<void> {
    try {
      const number = this.nextNumber();
      const head = rowsOp.head(op, sheet, options);
      this.#reading = { op, sheet: named(sheet), number };
      try {
        await this.#sendRead(head, rows, number);
      } finally {
        this.#reading = null;
      }
    } catch (error) {
      this.#failure ??= { error };
      throw error;
    }
  }

  async #sendRead(head: string, rows: AsyncIterable<unknown>, number: number): Promise<void> {
    if (this.handle.stopped) {
      return;
    }
    const lines = new RowsOpLines(head, this.zone, this.lineBytes);
    // Leaving the loop by `return` or by an exception of its body closes the
    // iterator of the rows, and waits for it.
    for await (const row of rows) {
      // `build` may have ended, and the session be closed, while the row was
      // awaited.
      this.handle.check();
      const line = lines.add(row);
      if (line !== null && this.sendLine(line, number)) {
        return;
      }
    }
    this.sendLine(lines.end(), number);
  }
}

// How a message names `sheet`: an object or an array by its kind, any other value
// as JSON that goes through {@link quoted.of}. Nothing of the caller's object is
// read again.
function named(sheet: unknown): string {
  // JSON.stringify leaves U+2028 and the format characters as they are.
  return typeof sheet === 'object' ? opJson.kind(sheet) : quoted.of(JSON.stringify(sheet));
}
