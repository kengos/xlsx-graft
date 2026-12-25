/** What a write session returns as the value of its {@link Result}. */

import type { Diagnostic } from './diagnostic.js';

/**
 * One sheet of the workbook a write session wrote.
 *
 * `firstRow` and `lastRow` are the first and last row with a cell or a height
 * that the session wrote to the sheet, not the extent of the sheet; both are
 * `null` when the session wrote no row to it.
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

/** Where the engine stopped a write session. */
export class WriteOutputStop {
  /**
   * Which call of the op methods in `build` wrote the op the session stopped
   * at, counted from 0; a call that threw counts too.
   */
  readonly call: number;
  /**
   * Which element of the rows given to a row method the session stopped at,
   * counted from 0; `null` for any other call.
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
 * In this version `sheets` and `carriedDiagnostics` are always empty, and
 * `stylesPart` and `stop` are always `null`.
 */
export class WriteOutput {
  /**
   * The bytes of the workbook a session in memory wrote, when its result is
   * ok; `null` for a session that wrote a file and for a result that is not ok.
   */
  readonly workbook: Uint8Array | null;
  /** The sheets of the workbook written, in its order. */
  readonly sheets: readonly WriteOutputSheet[];
  /** `null` when the result is not ok, and when the styles part cannot be read. */
  readonly stylesPart: WriteOutputStylesPart | null;
  /** The findings of the workbook written that the input workbook had too. */
  readonly carriedDiagnostics: readonly Diagnostic[];
  /** Set only when the engine stopped the session at an op a call of `build` wrote. */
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
