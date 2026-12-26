/** The session a `Writer` gives the `build` of one of its calls. */

import { ContentOps } from './contentOps.js';
import * as opJson from './opJson.js';
import type { OpSender } from './opSender.js';

/**
 * The session a {@link Writer} gives its `build` function: the ops of the
 * write are written on it. It has no way to close or save the session; the
 * writer saves when `build` returns, and a session used after that throws a
 * {@link ClosedError}. A caller does not make one.
 *
 * There is a method for each op except `create`, `open` and `save`, which the
 * writer sends, with the name of the op; `styleCell` writes a `cell` op too.
 * The keys an op requires are the positional arguments. A required key that is
 * `null` is sent as `null`, and one that is `undefined` is a TypeError. The
 * optional keys are the keys of the last argument, an options object: one that
 * is `null` or `undefined` is not sent, and a key that is not an option of the
 * method is a TypeError. A value inside an option, such as `font`, is sent with
 * its keys unchanged, without the keys that are `undefined`.
 *
 * A method does not check what a value holds: a value the engine does not take
 * stops the session, and the {@link Result} of the writer's call says why. Once
 * the engine has stopped the session, a method still checks its arguments but
 * sends nothing. A row method is the exception for its rows: it reads no rows
 * then, so it does not throw for a row or a cell in them.
 *
 * Every call of a method counts toward the `call` of {@link WriteOutputStop},
 * one that throws included.
 *
 * Every method throws a TypeError for a value of a type JSON does not have (a
 * BigInt, a function, a symbol, an instance of a class such as a `Map`), for an
 * object that contains itself and for an object with an enumerable key that is a
 * symbol.
 * `cell` and the row methods take a `Date`, a `CalendarDate`, a `TimeOfDay` and
 * a `CellError` as the value of a cell. Every method throws a RangeError for
 * NaN, an infinity or a string with a lone surrogate, and a {@link ClosedError}
 * once `build` has ended, or once an exception has interrupted the session
 * while it held or sent an op (its `cause` is that exception).
 *
 * @example
 * ```ts
 * const result = new Writer().create('out.xlsx', (book) => {
 *   book.addSheet('Sales');
 *   book.style('Head', { font: { bold: true } });
 *   book.rows('Sales', [[Cell.string('Item', { style: 'Head' })], ['tea']]);
 *   book.columnWidth('Sales', 'A', 20);
 * });
 * ```
 */
export class WriteSession extends ContentOps {
  readonly #ops: OpSender;

  constructor(ops: OpSender) {
    super(ops);
    this.#ops = ops;
  }

  /**
   * Writes one op, an object by the engine's names, as one line; no key is
   * renamed and no value is changed. Each value is read once, and a `toJSON`
   * method is not called. Once the engine has stopped the session,
   * the op is still checked, and counted, but not sent.
   *
   * Throws a TypeError for `undefined` anywhere and for a value of a type JSON
   * does not have, such as a `Date`.
   */
  rawOp(op: Readonly<Record<string, unknown>>): void {
    this.#ops.send(() => opJson.line(op));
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
    return this.#ops.stopped;
  }
}
