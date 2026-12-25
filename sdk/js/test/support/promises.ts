/** What the tests of the promises of the row methods of an async session share. */

import { setImmediate as nextTurn } from 'node:timers/promises';
import type { WriteRow } from '../../src/index.js';

/** How `promise` settled, with its value or reason. */
export async function settled(promise: PromiseLike<unknown>): Promise<[string, unknown]> {
  try {
    return ['fulfilled', await promise];
  } catch (error) {
    return ['rejected', error];
  }
}

/** The reasons of the rejections no code handled while `run` and one turn after it ran. */
export async function unhandled(run: () => Promise<void>): Promise<unknown[]> {
  const listeners = process.listeners('unhandledRejection');
  const found: unknown[] = [];
  process.removeAllListeners('unhandledRejection');
  process.on('unhandledRejection', (reason) => found.push(reason));
  try {
    await run();
    await nextTurn();
  } finally {
    process.removeAllListeners('unhandledRejection');
    for (const listener of listeners) {
      process.on('unhandledRejection', listener);
    }
  }
  return found;
}

/** An async iterable whose next row is given only by `give`, and its end by `end`. */
export function manual() {
  let waiting = Promise.withResolvers<IteratorResult<WriteRow>>();
  const log = {
    returned: 0,
    give(row: WriteRow) {
      const { resolve } = waiting;
      waiting = Promise.withResolvers();
      resolve({ done: false, value: row });
    },
    end() {
      waiting.resolve({ done: true, value: undefined });
    },
    rows: {
      [Symbol.asyncIterator]: (): AsyncIterator<WriteRow> => ({
        next: () => waiting.promise,
        return: async () => {
          log.returned += 1;
          return { done: true, value: undefined };
        },
      }),
    } satisfies AsyncIterable<WriteRow>,
  };
  return log;
}
