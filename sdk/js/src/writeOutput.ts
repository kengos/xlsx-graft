/** What a write session returns as the value of its {@link Result}. */

import type { Diagnostic } from './diagnostic.js';

/**
 * One sheet of the workbook a write session wrote.
 *
 * `firstRow` and `lastRow` are the first and last row with a cell or a height
 * that the session wrote to the sheet, not the extent of the sheet. For a sheet
 * the session added they are the rows of the `rows` and `cell` ops; for a sheet
 * the workbook had, the rows of the `appendRows` and `replaceRows` ops (the
 * rows that `cell` and `rowHeight` ops write to such a sheet are not counted).
 * After `appendRows` the rows above `firstRow` are still in the sheet, and
 * after `appendRows` or `replaceRows`, `lastRow` is also the last row of the
 * sheet. Both are `null` when the session wrote no row that is counted.
 */
export class WriteOutputSheet {
  readonly name: string;
  /** Whether the session added the sheet. */
  readonly added: boolean;
  readonly firstRow: number | null;
  readonly lastRow: number | null;
  /**
   * `appendRows` or `replaceRows` when one of those ops named a sheet the
   * workbook had before the session, and `null` for every other sheet. `null`
   * does not mean the sheet is unchanged.
   */
  readonly rowsOp: string | null;

  constructor(
    name: string,
    added: boolean,
    firstRow: number | null,
    lastRow: number | null,
    rowsOp: string | null,
  ) {
    this.name = name;
    this.added = added;
    this.firstRow = firstRow;
    this.lastRow = lastRow;
    this.rowsOp = rowsOp;
    Object.freeze(this);
  }
}

/**
 * The count of the cell formats in the styles part of the workbook a write
 * session wrote.
 */
export class WriteOutputStylesPart {
  /** How many cell formats the part has; 0 for a workbook with no styles part. */
  readonly cellFormats: number;
  /** `cellFormats` less the number the workbook had before the session. */
  readonly cellFormatsAdded: number;

  constructor(cellFormats: number, cellFormatsAdded: number) {
    this.cellFormats = cellFormats;
    this.cellFormatsAdded = cellFormatsAdded;
    Object.freeze(this);
  }
}

/**
 * Where the engine stopped a write session. The package adds it to the value of
 * the result, not to the diagnostics, whose `location.line` is a line of what
 * the package sent to the engine, not a call of `build`.
 */
export class WriteOutputStop {
  /**
   * Which call of the op methods in `build` wrote the op the session stopped
   * at, counted from 0; a call of `rawOp` or `styleCell` counts as one, and a
   * call that threw is counted too.
   */
  readonly call: number;
  /**
   * Which element of the rows given to a row method the session stopped at,
   * counted from 0; `null` for any other call. It is always `null` in this
   * version: a row method sends all rows of a call as one op and records no
   * position of a row in it.
   */
  readonly item: number | null;

  constructor(call: number, item: number | null) {
    this.call = call;
    this.item = item;
    Object.freeze(this);
  }
}

/**
 * The value of the {@link Result} of a write session, of a failed one too. The
 * value of the result is `null` only when the package got no result JSON it
 * could read, or when the engine made no session (`build` is then not called).
 *
 * When the result is not ok, `workbook` is `null`, `sheets` is empty and
 * `stylesPart` is `null`.
 */
export class WriteOutput {
  /**
   * The bytes of the workbook a session in memory wrote, when its result is
   * ok; `null` for a session that wrote a file and for a result that is not ok.
   */
  readonly workbook: Uint8Array | null;
  /**
   * The sheets of the workbook written, in its order, hidden sheets included.
   * Empty when the result is not ok, and when the workbook part of an opened
   * workbook cannot be read and the session wrote no op that changes the list
   * of sheets (such as `addSheet`).
   */
  readonly sheets: readonly WriteOutputSheet[];
  /** `null` when the result is not ok, and when the styles part cannot be read. */
  readonly stylesPart: WriteOutputStylesPart | null;
  /**
   * The findings of the workbook written that the input workbook had too;
   * empty when the workbook written was not verified.
   */
  readonly carriedDiagnostics: readonly Diagnostic[];
  /**
   * Where the engine stopped the session. It is set only when the engine stopped
   * the session at the send of an op that a call of `build` wrote. It is `null`
   * when the session stopped at the `create`, `open` or `save` line, at a fault
   * the engine finds when the session ends after the last chunk is sent (not at
   * a send; the `location.line` of its diagnostic is the line of the op, which
   * may be in any chunk), when the engine stopped the session for a fault whose
   * diagnostic has no `line` (a part of the input workbook that cannot be read,
   * or an `io` error), and when it did not stop.
   */
  readonly stop: WriteOutputStop | null;

  constructor(
    workbook: Uint8Array | null,
    sheets: readonly WriteOutputSheet[],
    stylesPart: WriteOutputStylesPart | null,
    carriedDiagnostics: readonly Diagnostic[],
    stop: WriteOutputStop | null,
  ) {
    this.workbook = workbook;
    this.sheets = Object.freeze([...sheets]);
    this.stylesPart = stylesPart;
    this.carriedDiagnostics = Object.freeze([...carriedDiagnostics]);
    this.stop = stop;
    Object.freeze(this);
  }
}
