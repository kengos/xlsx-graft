/**
 * The handle of one write session: it holds the lines of the session and sends
 * them to the engine in one chunk when 64 KiB are held, when `stopped` is read
 * and when the session is finished, and records whether the engine stopped the
 * session. Not exported from the package.
 */

import type { AddonFinished, AddonWrite } from './addon.js';
import { ClosedError } from './errors.js';
import * as statusDiagnostic from './statusDiagnostic.js';

const CHUNK_BYTES = 64 << 10;

/** What {@link WriteHandle.finish} returns. */
export interface Finished extends AddonFinished {
  /**
   * The number of the op method call that wrote line `line` of the session (a
   * line number of the engine's diagnostic, counted from 1; the `create` or
   * `open` line is 1). `null` when the line is not in the chunk the engine
   * stopped the session in, and when no call wrote it (the first line and the
   * `save` line).
   */
  callAt(line: number): number | null;
}

/**
 * An exception that leaves the code that holds or sends lines interrupts the
 * session: the handle cannot tell then whether the engine took the lines, so it
 * never sends them again and saves nothing. The mark that says so is set before
 * that code and cleared after it, so the session counts as interrupted whatever
 * was thrown, `undefined` included. The `cause` of the ClosedError is what was
 * thrown.
 */
export class WriteHandle {
  readonly #write: AddonWrite;
  // The lines held, each with its line break, and the number of the call that
  // wrote each (`null` for a line no call wrote).
  #lines: string[] = [];
  #numbers: (number | null)[] = [];
  #bytes = 0;
  // How many lines the engine took, and the call numbers of the lines of the
  // chunk it stopped the session in.
  #sent = 0;
  #stoppedNumbers: (number | null)[] = [];
  #stopped = false;
  #finished = false;
  #closed = false;
  #running = false;
  #interrupt: unknown;
  #calls = 0;

  /** `first` is the `create` or `open` line, without a line break. */
  constructor(write: AddonWrite, first: string) {
    this.#write = write;
    this.#hold(first, null);
  }

  /**
   * The number of this call of an op method, counted from 0.
   *
   * Throws a {@link ClosedError} once the session has ended or was interrupted.
   */
  nextNumber(): number {
    this.#check();
    return this.#calls++;
  }

  /**
   * Holds the line `json` (without a line break) that the call `number` wrote,
   * and sends the lines held when they are 64 KiB or more. Does nothing when
   * the engine has stopped the session.
   *
   * Throws as {@link nextNumber} does.
   */
  line(json: string, number: number | null): void {
    this.#run(() => {
      if (this.#stopped) {
        return;
      }
      this.#hold(json, number);
      if (this.#bytes >= CHUNK_BYTES) {
        this.#flush();
      }
    });
  }

  /**
   * Whether the engine has stopped the session; the lines held are sent first.
   * `true`, with nothing sent, when the session was interrupted.
   *
   * Throws a {@link ClosedError} once the session has ended.
   */
  get stopped(): boolean {
    if (this.#running && !this.#closed && !this.#finished) {
      return true;
    }
    return this.#run(() => {
      this.#flush();
      return this.#stopped;
    });
  }

  /**
   * Sends the `save` line, unless the engine has stopped the session, and ends
   * the session.
   *
   * Throws as {@link nextNumber} does.
   */
  finish(save: string): Finished {
    return this.#run(() => {
      this.#finished = true;
      if (!this.#stopped) {
        this.#hold(save, null);
      }
      this.#flush();
      const finished = this.#write.finish();
      return { ...finished, callAt: (line: number) => this.#callAt(line) };
    });
  }

  /**
   * Closes the session; one not finished saves nothing. Does nothing the second
   * time. Never throws: it also runs after `build` threw, and an exception from
   * the close would replace the one `build` threw. A session never closed is
   * closed by the addon when its `AddonWrite` object is garbage collected.
   */
  close(): void {
    if (this.#closed) {
      return;
    }
    this.#closed = true;
    try {
      this.#write.close();
    } catch {}
  }

  #check(): void {
    if (this.#closed || this.#finished) {
      throw new ClosedError('the write session has ended');
    }
    if (this.#running) {
      throw new ClosedError(
        'an exception interrupted the write session while it held or sent an op, ' +
          'so nothing is saved; run the whole write again',
        { cause: this.#interrupt },
      );
    }
  }

  // Runs `body`, which changes what the handle holds or calls the engine. An
  // exception that leaves `body` leaves `#running` true, so no later body runs.
  #run<T>(body: () => T): T {
    this.#check();
    try {
      this.#running = true;
      const value = body();
      this.#running = false;
      return value;
    } catch (error) {
      this.#interrupt = error;
      throw error;
    }
  }

  #hold(json: string, number: number | null): void {
    const line = `${json}\n`;
    this.#lines.push(line);
    this.#numbers.push(number);
    this.#bytes += Buffer.byteLength(line);
  }

  // Sends the lines held, if any. A status other than OK (the engine stopped
  // the session, or failed) means no more is sent.
  #flush(): void {
    if (this.#lines.length === 0) {
      return;
    }
    const status = this.#write.send(Buffer.from(this.#lines.join('')));
    if (status === statusDiagnostic.OK) {
      this.#sent += this.#lines.length;
    } else {
      this.#stopped = true;
      this.#stoppedNumbers = this.#numbers;
    }
    this.#lines = [];
    this.#numbers = [];
    this.#bytes = 0;
  }

  #callAt(line: number): number | null {
    return this.#stoppedNumbers[line - this.#sent - 1] ?? null;
  }
}
