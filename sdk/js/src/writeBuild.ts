/** The `build` function of a write session, and the checks of it and of what it returns. */

import { types } from 'node:util';
import type { AsyncWriteSession } from './asyncWriteSession.js';
import type { WriteSession } from './writeSession.js';

/**
 * What a synchronous entry of a `Writer` takes as `build`: a function called
 * with the session, which writes its ops before it returns. A function whose
 * return type is a promise or a generator does not type-check; one whose return
 * type only may be a promise (`void | Promise<void>`) does, and is refused at
 * run time.
 */
export type WriteBuild<T> = (
  session: WriteSession,
) => T &
  (T extends PromiseLike<unknown> | Iterator<unknown> | AsyncIterator<unknown>
    ? 'build must be synchronous: use createAsync'
    : unknown);

/** What an async entry of a `Writer` takes as `build`. */
export type AsyncBuild = (session: AsyncWriteSession) => PromiseLike<unknown>;

/** A synchronous entry; the async one is this name followed by `Async`. */
export type Entry = 'create' | 'createBytes' | 'open' | 'openBytes';

/** Throws a TypeError when `build` is not a function. */
export function checkFunction(build: unknown): void {
  if (typeof build !== 'function') {
    throw new TypeError('`build` is not a function: it is called with the session of the write');
  }
}

/**
 * Throws a TypeError when the `build` of the synchronous entry `entry`
 * returned a promise (or another thenable) or a generator, as its ops may not
 * be written yet.
 */
export function checkSynchronous(returned: unknown, entry: Entry): void {
  if (isThenable(returned)) {
    // The TypeError tells the caller; a rejection of the promise afterwards
    // must not end the process as an unhandled one.
    returned.then(undefined, () => {});
    throw new TypeError(
      `\`build\` returned a promise: nothing was saved. \`${entry}\` saves when \`build\` ` +
        `returns; use \`${entry}Async\` for an async \`build\``,
    );
  }
  if (types.isGeneratorObject(returned)) {
    throw new TypeError(
      `\`build\` returned a generator, whose body was not run: nothing was saved. \`${entry}\` ` +
        'calls `build` as a plain function',
    );
  }
}

/** Throws a TypeError for a `build` of an async entry that returned no thenable. */
export function checkPromise(returned: unknown, entry: Entry): void {
  if (!isThenable(returned)) {
    throw new TypeError(
      `\`build\` returned no promise: nothing was saved. \`${entry}Async\` saves when the ` +
        `promise \`build\` returns is fulfilled; use \`${entry}\` for a synchronous \`build\``,
    );
  }
}

function isThenable(value: unknown): value is PromiseLike<unknown> {
  return typeof (value as { then?: unknown } | null | undefined)?.then === 'function';
}
