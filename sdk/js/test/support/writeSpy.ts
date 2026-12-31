/** Records what the write sessions of a test send to the engine addon, and the calls they make. */

import { createRequire } from 'node:module';
import type { Addon, AddonWrite } from '../../src/addon.js';
import { engineAddon } from './engine.js';

/** What the sessions of a test did with the addon. */
export interface Spy {
  /** Each chunk sent, as text. */
  chunks: string[];
  /** Which factory made each session: `path` or `bytes`. */
  made: string[];
  finished: number;
  closed: number;
  /** Returned in place of a session, as the addon does for one it could not make. */
  refused: { status: number; message?: string; detail?: string } | null;
  /** Thrown by the next `send`, after the engine took its chunk. */
  thrownAfterSend: Error | null;
  /** Every line sent, across the chunks, each with its line break. */
  sent(): string;
  /** Puts the addon's own `Write` back. */
  restore(): void;
}

/**
 * Replaces the addon's `Write` with one that records each call and passes it on
 * to the engine. The addon's factory methods cannot be spied on in place.
 */
export function spyOnWrite(): Spy {
  const addon = createRequire(import.meta.url)(engineAddon()) as Addon;
  const real = addon.Write;
  const spy: Spy = {
    chunks: [],
    made: [],
    finished: 0,
    closed: 0,
    refused: null,
    thrownAfterSend: null,
    sent: () => spy.chunks.join(''),
    restore: () => {
      addon.Write = real;
    },
  };
  const recorded = (made: string, start: () => AddonWrite): AddonWrite => {
    spy.made.push(made);
    if (spy.refused) {
      return spy.refused as AddonWrite;
    }
    const write = start();
    return {
      status: write.status,
      message: write.message ?? null,
      detail: write.detail ?? null,
      send(chunk) {
        spy.chunks.push(chunk.toString('utf8'));
        const status = write.send(chunk);
        const thrown = spy.thrownAfterSend;
        if (thrown) {
          spy.thrownAfterSend = null;
          throw thrown;
        }
        return status;
      },
      finish() {
        spy.finished += 1;
        return write.finish();
      },
      close() {
        spy.closed += 1;
        write.close();
      },
    };
  };
  addon.Write = {
    path: (input, output, options) => recorded('path', () => real.path(input, output, options)),
    bytes: (input, options) => recorded('bytes', () => real.bytes(input, options)),
  };
  return spy;
}
