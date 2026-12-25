/** The session a `Writer` gives the `build` of one of its calls. */

import * as opJson from './opJson.js';
import type { WriteHandle } from './writeHandle.js';

/**
 * The session a {@link Writer} gives its `build` function: the ops of the
 * write are written on it. It has no way to close or save the session; the
 * writer saves when `build` returns, and a session used after that throws a
 * {@link ClosedError}. A caller does not make one.
 *
 * @example
 * ```ts
 * const result = new Writer().create('out.xlsx', (book) => {
 *   book.rawOp({ op: 'addSheet', name: 'Sheet1' });
 *   if (book.stopped) return;
 * });
 * ```
 */
export class WriteSession {
  readonly #handle: WriteHandle;

  constructor(handle: WriteHandle) {
    this.#handle = handle;
  }

  /**
   * Writes one op, an object by the engine's names, as one line; no key is
   * renamed and no value is changed. Once the engine has stopped the session,
   * the op is still checked, and counted, but not sent.
   *
   * Every call counts toward the `call` of {@link WriteOutputStop}, one that
   * throws included.
   *
   * Throws a TypeError for `undefined` anywhere, for a value of a type JSON
   * does not have (a BigInt, a function, a symbol, an instance of a class such
   * as a `Date` or a `Map`) and for an object that contains itself, a
   * RangeError for NaN, an infinity or a string with a lone surrogate, and a
   * {@link ClosedError} once `build` has ended, or once an exception has
   * interrupted the session while it held or sent an op (its `cause` is that
   * exception).
   */
  rawOp(op: Readonly<Record<string, unknown>>): void {
    const number = this.#handle.nextNumber();
    this.#handle.line(opJson.line(op), number);
  }

  /**
   * Whether the engine has stopped the session, as it does at the first op
   * that is not valid or is refused. Reading it sends the ops written so far
   * first. Once the engine has stopped the session, an op written sends
   * nothing, and the {@link Result} of the writer's call says why. It is true
   * too, with nothing sent, once an exception has interrupted the session; an
   * op written then throws a {@link ClosedError}, and so does the writer's call.
   *
   * Throws a {@link ClosedError} once `build` has ended.
   */
  get stopped(): boolean {
    return this.#handle.stopped;
  }
}
