/**
 * Writes workbooks through the engine addon: a session that creates a workbook
 * or opens one, takes the ops the caller writes in a `build` function, and saves
 * it, under the host's policy and the rules of the caller.
 */

import type { AsyncWriteSession } from './asyncWriteSession.js';
import type { Result } from './result.js';
import type { AsyncBuild, WriteBuild } from './writeBuild.js';
import type { WriteCreateOptions, WriteOpenOptions } from './writeOptions.js';
import type { WriteOutput } from './writeOutput.js';
import type { Rest } from './writePlan.js';
import * as writePlan from './writePlan.js';
import * as writeRun from './writeRun.js';
import type { WriterOptions } from './writerSetup.js';
import * as writerSetup from './writerSetup.js';

/**
 * Writes workbooks under the host's policy (given to the constructor, which
 * has the engine check it) and the rules of the caller (given to each call).
 *
 * A writer does not change once it is made, and each call has a session of its
 * own. `build` writes the ops on the session it is called with, and the way it
 * ends decides whether the session is saved:
 *
 * - it throws: nothing is saved, and the entry throws the same exception.
 * - it returns a promise or a generator to a synchronous entry: nothing is
 *   saved, and a TypeError is thrown.
 * - it returns anything else to a synchronous entry, or a promise that is
 *   fulfilled to an async one: the writer sends the `save` op, and the engine
 *   writes the workbook if every op was valid and the workbook verifies. An
 *   async entry saves nothing and rejects its promise if a row method given an
 *   async iterable was rejected, or has not settled when the promise of
 *   `build` is fulfilled.
 * - it returns no promise to an async entry, or a promise that is rejected:
 *   nothing is saved, and the promise the entry returned is rejected, with a
 *   TypeError or with the reason of the promise of `build`.
 *
 * When `build` catches an exception that interrupted the session and returns,
 * the entry throws a {@link ClosedError}.
 *
 * The result is successful when the engine's `ok` is true and its `error` is
 * null; its diagnostics are the engine's. `error` is set when the engine made no
 * session (`build` is then not called) and when the host or the engine failed.
 * `error` is `null` when an op was not valid or the workbook did not verify: no
 * file is written and the diagnostics say why. Its value is a
 * {@link WriteOutput}, also when the result failed; it is `null` only when the
 * engine made no session, or returned no result JSON (it panicked, for example)
 * or one the package could not read.
 *
 * Every entry checks its arguments before it starts the session and calls
 * `build`. It throws a TypeError for a `build` that is not a function, options
 * that are not a plain object, options with a key that is not an option (the
 * rules go under `rules`), `rules` that are not a plain object or that have a
 * key that is not a rule, a `timezone` that is not a string, a date that is not a
 * `Date`, a path that is not a string or a `file:` URL, a URL that Node.js makes
 * no path of, `data` that is not a Uint8Array, or `rules` or a `default` that
 * hold a value of a type JSON does not have (a function, a BigInt, a `Map`, a
 * `Date`), an object that contains itself or an object with an enumerable key
 * that is a symbol; a RangeError for `rules` or a `default` that hold NaN or an
 * infinity, `rules` nested more than 100 objects and arrays deep, a `default`
 * that holds a string with a lone surrogate, a path with a lone surrogate, an
 * invalid `Date`, a year that is not from 1 to 9999 or a zone `Intl` does not
 * take. An async entry rejects the promise it returns for each of these.
 *
 * @example
 * ```ts
 * const writer = new Writer();
 * const result = writer.create('out.xlsx', { created: new Date() }, (book) => {
 *   book.addSheet('Sheet1');
 *   book.rows('Sheet1', [['Item', 'Count'], ['tea', 3]]);
 * });
 * for (const d of result.diagnostics) console.error(`${d.severity} ${d.code}: ${d.message}`);
 * if (result.error) console.error(result.error.message);
 * ```
 */
export class Writer {
  readonly #engine: writePlan.Engine;

  /**
   * Throws a {@link PolicyInvalidError} when the engine does not take the
   * policy, a {@link LibraryNotFoundError} when no engine addon is found, it
   * cannot be loaded, or it lacks a function this class calls, and a
   * TypeError for `options` or a policy that is not a plain object (for example
   * a `Map`), for a key of `options` that is not an option and for a policy
   * that holds a value of a type JSON does not have (a function, a BigInt, an
   * instance of a class such as a `Map` or a `Date`, `undefined` in an array),
   * an object that contains itself or an object with an enumerable key that is a
   * symbol, and a RangeError for a policy that holds NaN or an infinity or is
   * nested more than 100 objects and arrays deep. An `addon` that is not a string
   * is a TypeError too. It checks `options` and the values of the policy, then the
   * type of `addon`, and then looks for the addon, which checks the policy.
   */
  constructor(options: WriterOptions = {}) {
    this.#engine = writerSetup.call(options);
    Object.freeze(this);
  }

  /**
   * Creates a workbook from the engine's built-in blank one, calls `build`
   * with the session, and saves the workbook to the file at `output` (a path or
   * a `file:` URL), replaced whole or not at all. See {@link Writer} for the
   * result and for what is thrown.
   */
  create<T>(output: string | URL, build: WriteBuild<T>): Result<WriteOutput>;
  create<T>(
    output: string | URL,
    options: WriteCreateOptions | undefined,
    build: WriteBuild<T>,
  ): Result<WriteOutput>;
  create<T>(
    output: string | URL,
    ...rest: Rest<WriteCreateOptions, WriteBuild<T>>
  ): Result<WriteOutput> {
    const [options, build] = writePlan.split(rest);
    const plan = writePlan.create(
      this.#engine,
      'create',
      options,
      build,
      writePlan.newFile(output),
    );
    return writeRun.sync(plan, build);
  }

  /**
   * Like {@link Writer.create}, but waits for the promise `build` returns.
   * Each send to the engine, the save and the verification still block the
   * JavaScript thread. The workbook is saved when the promise is fulfilled,
   * and nothing is saved when it is rejected. Nothing is thrown: every
   * exception rejects the returned promise; for one `build` threw, the reason
   * is that same exception.
   *
   * `await` each row method of the session that is given an async iterable: a
   * call that is not awaited may save no workbook. See
   * {@link AsyncWriteSession}.
   *
   * A `build` whose promise never settles makes a call that never settles:
   * there is no timeout and no way to cancel. Give each wait in `build` a
   * timeout of its own; a `Promise.race` around this call does not close the
   * session.
   */
  createAsync(output: string | URL, build: AsyncBuild): Promise<Result<WriteOutput>>;
  createAsync(
    output: string | URL,
    options: WriteCreateOptions | undefined,
    build: AsyncBuild,
  ): Promise<Result<WriteOutput>>;
  async createAsync(
    output: string | URL,
    ...rest: Rest<WriteCreateOptions, AsyncBuild>
  ): Promise<Result<WriteOutput>> {
    const [options, build] = writePlan.split(rest);
    const plan = writePlan.create(
      this.#engine,
      'create',
      options,
      build,
      writePlan.newFile(output),
    );
    return writeRun.awaited(plan, build);
  }

  /**
   * As {@link Writer.create}, the workbook being returned in memory: the
   * `workbook` of the result's value is its bytes.
   */
  createBytes<T>(build: WriteBuild<T>): Result<WriteOutput>;
  createBytes<T>(
    options: WriteCreateOptions | undefined,
    build: WriteBuild<T>,
  ): Result<WriteOutput>;
  createBytes<T>(...rest: Rest<WriteCreateOptions, WriteBuild<T>>): Result<WriteOutput> {
    const [options, build] = writePlan.split(rest);
    const plan = writePlan.create(
      this.#engine,
      'createBytes',
      options,
      build,
      writePlan.newMemory(),
    );
    return writeRun.sync(plan, build);
  }

  /**
   * Like {@link Writer.createBytes}, but waits for the promise `build` returns.
   * Each send to the engine, the save and the verification still block the
   * JavaScript thread. The rest is as {@link Writer.createAsync} describes.
   */
  createBytesAsync(build: AsyncBuild): Promise<Result<WriteOutput>>;
  createBytesAsync(
    options: WriteCreateOptions | undefined,
    build: AsyncBuild,
  ): Promise<Result<WriteOutput>>;
  async createBytesAsync(
    ...rest: Rest<WriteCreateOptions, AsyncBuild>
  ): Promise<Result<WriteOutput>> {
    const [options, build] = writePlan.split(rest);
    const plan = writePlan.create(
      this.#engine,
      'createBytes',
      options,
      build,
      writePlan.newMemory(),
    );
    return writeRun.awaited(plan, build);
  }

  /**
   * Opens the workbook at `input`, calls `build` with the session and saves
   * the workbook to the file at `output`, as {@link Writer.create} does. The
   * workbook keeps its created date. A file that cannot be read is an `io`
   * `error` of the result, and `build` is called all the same: the session
   * reads the input itself.
   */
  open<T>(input: string | URL, output: string | URL, build: WriteBuild<T>): Result<WriteOutput>;
  open<T>(
    input: string | URL,
    output: string | URL,
    options: WriteOpenOptions | undefined,
    build: WriteBuild<T>,
  ): Result<WriteOutput>;
  open<T>(
    input: string | URL,
    output: string | URL,
    ...rest: Rest<WriteOpenOptions, WriteBuild<T>>
  ): Result<WriteOutput> {
    const [options, build] = writePlan.split(rest);
    const plan = writePlan.open(
      this.#engine,
      'open',
      options,
      build,
      writePlan.file(input, output),
    );
    return writeRun.sync(plan, build);
  }

  /**
   * Like {@link Writer.open}, but waits for the promise `build` returns.
   * Each send to the engine, the save and the verification still block the
   * JavaScript thread. The rest is as {@link Writer.createAsync} describes.
   */
  openAsync(
    input: string | URL,
    output: string | URL,
    build: AsyncBuild,
  ): Promise<Result<WriteOutput>>;
  openAsync(
    input: string | URL,
    output: string | URL,
    options: WriteOpenOptions | undefined,
    build: AsyncBuild,
  ): Promise<Result<WriteOutput>>;
  async openAsync(
    input: string | URL,
    output: string | URL,
    ...rest: Rest<WriteOpenOptions, AsyncBuild>
  ): Promise<Result<WriteOutput>> {
    const [options, build] = writePlan.split(rest);
    const plan = writePlan.open(
      this.#engine,
      'open',
      options,
      build,
      writePlan.file(input, output),
    );
    return writeRun.awaited(plan, build);
  }

  /**
   * As {@link Writer.open}, the workbook being the bytes of `data`, which the
   * engine copies, and the workbook written being returned in memory.
   */
  openBytes<T>(data: Uint8Array, build: WriteBuild<T>): Result<WriteOutput>;
  openBytes<T>(
    data: Uint8Array,
    options: WriteOpenOptions | undefined,
    build: WriteBuild<T>,
  ): Result<WriteOutput>;
  openBytes<T>(
    data: Uint8Array,
    ...rest: Rest<WriteOpenOptions, WriteBuild<T>>
  ): Result<WriteOutput> {
    const [options, build] = writePlan.split(rest);
    const plan = writePlan.open(this.#engine, 'openBytes', options, build, writePlan.memory(data));
    return writeRun.sync(plan, build);
  }

  /**
   * Like {@link Writer.openBytes}, but waits for the promise `build` returns.
   * Each send to the engine, the save and the verification still block the
   * JavaScript thread. The rest is as {@link Writer.createAsync} describes.
   */
  openBytesAsync(data: Uint8Array, build: AsyncBuild): Promise<Result<WriteOutput>>;
  openBytesAsync(
    data: Uint8Array,
    options: WriteOpenOptions | undefined,
    build: AsyncBuild,
  ): Promise<Result<WriteOutput>>;
  async openBytesAsync(
    data: Uint8Array,
    ...rest: Rest<WriteOpenOptions, AsyncBuild>
  ): Promise<Result<WriteOutput>> {
    const [options, build] = writePlan.split(rest);
    const plan = writePlan.open(this.#engine, 'openBytes', options, build, writePlan.memory(data));
    return writeRun.awaited(plan, build);
  }
}
