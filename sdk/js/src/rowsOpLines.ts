/**
 * Splits the rows of one call of a row method into the lines of one or more
 * ops. Not exported from the package.
 */

import * as rowJson from './rowJson.js';
import type { Zone } from './zone.js';

/** The line of one op of rows, without its line break. */
export interface RowsLine {
  readonly json: string;
  /**
   * Which element of the rows of the call the first row of the line is, from 0;
   * 0 for a line that holds no row.
   */
  readonly firstItem: number;
}

/** The most bytes of a line of more than one row, when the policy allows as many. */
const LINE_BYTES = 64 << 10;

/**
 * The most bytes of an op line of more than one row; a row that alone takes more
 * gets a line of its own. `policyJson` is the JSON of the policy the engine
 * accepted, `'null'` for none.
 */
export function lineBytes(policyJson: string): number {
  const policy = JSON.parse(policyJson) as { maxOpsLineBytes?: number } | null;
  return Math.min(LINE_BYTES, policy?.maxOpsLineBytes ?? LINE_BYTES);
}

/**
 * Takes the rows one at a time and returns each op line once it is complete.
 * It holds only the rows of the line it is making. It does not read the rows,
 * so a synchronous and an asynchronous iteration can both give them.
 */
export class RowsOpLines {
  readonly #start: string;
  readonly #zone: Zone;
  readonly #limit: number;
  // The JSON of each row of the line being made, the bytes of that line with
  // its end, and how many rows were taken in all.
  #rows: string[] = [];
  #bytes: number;
  #count = 0;

  /**
   * `head` is what `head` of `rowsOp.ts` returns, and `limit` the most bytes of a
   * line of more than one row, without its line break.
   */
  constructor(head: string, zone: Zone, limit: number) {
    this.#start = `${head},"rows":[`;
    this.#zone = zone;
    this.#limit = limit;
    this.#bytes = this.#emptyBytes();
  }

  /**
   * Takes `row`. When it would make the line longer than the limit, returns the
   * line of the rows before it, and starts the next line with `row`; otherwise
   * returns `null`. A row that alone makes a line longer than the limit gets a
   * line of its own.
   *
   * Throws as {@link rowJson.text} does; nothing is taken then.
   */
  add(row: unknown): RowsLine | null {
    const text = rowJson.text(row, this.#count, this.#zone);
    const bytes = Buffer.byteLength(text);
    let complete: RowsLine | null = null;
    if (this.#rows.length > 0 && this.#bytes + 1 + bytes > this.#limit) {
      complete = this.end();
      this.#rows = [];
      this.#bytes = this.#emptyBytes();
    }
    // A comma separates the row from the one before it.
    this.#bytes += (this.#rows.length > 0 ? 1 : 0) + bytes;
    this.#rows.push(text);
    this.#count++;
    return complete;
  }

  /** The line of the rows not yet returned, which has no row when no row was taken. */
  end(): RowsLine {
    return {
      json: `${this.#start}${this.#rows.join(',')}]}`,
      firstItem: this.#count - this.#rows.length,
    };
  }

  #emptyBytes(): number {
    return Buffer.byteLength(this.#start) + ']}'.length;
  }
}
