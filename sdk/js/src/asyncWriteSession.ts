/** The session a `Writer` gives the `build` of one of its async calls. */

import type { AsyncOpSender } from './asyncOpSender.js';
import type { RowsOptions } from './contentOps.js';
import * as rowsOp from './rowsOp.js';
import { WriteSession } from './writeSession.js';
import type { WriteRow } from './writeValues.js';

/**
 * The session an async entry of a {@link Writer} (`createAsync`, `openAsync`,
 * `createBytesAsync`, `openBytesAsync`) gives its `build`. It has the methods of a
 * {@link WriteSession}; a session used after the promise of `build` has
 * settled throws a {@link ClosedError}.
 *
 * The row methods (`rows`, `appendRows`, `replaceRows`) also take an async
 * iterable, and then return a promise. A synchronous iterable is taken as a
 * {@link WriteSession} takes it, and so is a value with both iterators; the
 * method then returns nothing.
 *
 * For a row method given an async iterable:
 *
 * - `await` the method. A call that is not awaited may save no workbook.
 * - Until the promise of the method settles, no other op is sent: an op method,
 *   `rawOp` and a row method given a synchronous iterable throw a TypeError, and
 *   a row method given an async iterable rejects with one. `stopped` still
 *   answers. One exception: when the iterator of a synchronous iterable, while
 *   a row method reads that iterable, calls a row method given an async
 *   iterable, the first row method sends all its rows before the second one
 *   sends any.
 * - Every exception of the method rejects the promise, also one for a wrong
 *   argument. A session in which such a promise was rejected is not saved, even
 *   when `build` catches the exception: the promise of the `Writer`'s method is
 *   rejected with the first such exception. When the promise of `build` is
 *   rejected, the `Writer`'s method is rejected with the reason of that promise.
 * - A method that stops reading before the last row (the engine stopped the
 *   session, or a row is refused) calls the `return()` of the iterator and waits
 *   for it. When `build` ends while a method is still reading, the `Writer`'s
 *   method does not wait for the row method or its iterator.
 *
 * @example
 * ```ts
 * await new Writer().createAsync('out.xlsx', async (book) => {
 *   book.addSheet('Orders');
 *   // A cursor that `for await` can read.
 *   await book.rows('Orders', database.orders());
 * });
 * ```
 */
export class AsyncWriteSession extends WriteSession {
  readonly #ops: AsyncOpSender;

  constructor(ops: AsyncOpSender) {
    super(ops);
    this.#ops = ops;
  }

  /** As {@link WriteSession.rows}. */
  override rows(sheet: string, rows: Iterable<WriteRow>, options?: RowsOptions): void;
  /**
   * As {@link WriteSession.rows}, for an async iterable. `await` the promise: a
   * session in which it was rejected is not saved. {@link AsyncWriteSession}
   * describes the rest.
   */
  override rows(sheet: string, rows: AsyncIterable<WriteRow>, options?: RowsOptions): Promise<void>;
  override rows(sheet: string, rows: unknown, options?: RowsOptions): Promise<void> | undefined {
    return this.#send('rows', sheet, rows, options);
  }

  /** As {@link WriteSession.appendRows}. */
  override appendRows(sheet: string, rows: Iterable<WriteRow>, options?: RowsOptions): void;
  /**
   * As {@link WriteSession.appendRows}, for an async iterable. `await` the promise: a
   * session in which it was rejected is not saved. {@link AsyncWriteSession}
   * describes the rest.
   */
  override appendRows(
    sheet: string,
    rows: AsyncIterable<WriteRow>,
    options?: RowsOptions,
  ): Promise<void>;
  override appendRows(
    sheet: string,
    rows: unknown,
    options?: RowsOptions,
  ): Promise<void> | undefined {
    return this.#send('appendRows', sheet, rows, options);
  }

  /** As {@link WriteSession.replaceRows}. */
  override replaceRows(sheet: string, rows: Iterable<WriteRow>, options?: RowsOptions): void;
  /**
   * As {@link WriteSession.replaceRows}, for an async iterable. `await` the promise: a
   * session in which it was rejected is not saved. {@link AsyncWriteSession}
   * describes the rest.
   */
  override replaceRows(
    sheet: string,
    rows: AsyncIterable<WriteRow>,
    options?: RowsOptions,
  ): Promise<void>;
  override replaceRows(
    sheet: string,
    rows: unknown,
    options?: RowsOptions,
  ): Promise<void> | undefined {
    return this.#send('replaceRows', sheet, rows, options);
  }

  #send(
    op: string,
    sheet: unknown,
    rows: unknown,
    options: RowsOptions | undefined,
  ): Promise<void> | undefined {
    if (rowsOp.isAsync(rows)) {
      return this.#ops.readRows(op, sheet, rows, options);
    }
    this.#ops.sendRows(op, sheet, rows, options);
    return undefined;
  }
}
