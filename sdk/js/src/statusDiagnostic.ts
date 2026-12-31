/**
 * Turns a C ABI status other than `XLSX_GRAFT_OK` into a {@link Diagnostic},
 * for a status the engine keeps no failure of: one with no book to keep it
 * (an open), or after which its diagnostics cannot be read (a panic).
 *
 * The statuses that refuse a sheet are named as `xlsx-graft read` names them
 * in its end line's `error.code`; the book's diagnostics say them in full,
 * naming the sheet. The others name the status codes of
 * engine/capi/include/xlsx_graft.h.
 *
 * It also makes the `error` diagnostics of this package's own failures:
 * {@link of} of a message that is ready, {@link quoting} of a sentence that
 * quotes a text of the caller's or the system's.
 */

import { Diagnostic } from './diagnostic.js';
import * as quoted from './quoted.js';

export const OK = 0;
export const INVALID_ARG = 4;
/**
 * A value of a view's options the engine refuses. It is thrown as a RangeError
 * and never becomes a Result's `error`, so it is not in the table below.
 */
export const REQUEST_INVALID = 11;

const CODES: ReadonlyMap<number, readonly [string, string]> = new Map([
  [1, ['null_arg', 'the engine was passed a null pointer']],
  [2, ['panic', 'the engine panicked; the call did not complete']],
  [3, ['io', 'the host failed to open, read or write a file']],
  [INVALID_ARG, ['invalid_arg', 'the engine was passed text that is not UTF-8']],
  [5, ['workbook_unreadable', 'the workbook cannot be read; the diagnostics say why']],
  [6, ['sheet_not_found', 'no such sheet']],
  [7, ['sheet_ambiguous', 'more than one sheet has the name, letter case aside']],
  [8, ['sheet_not_worksheet', 'the sheet is not a worksheet']],
  [9, ['sheet_unreadable', 'the sheet cannot be read; the diagnostics say why']],
  [10, ['closed', "the rows' book was closed"]],
]);

/**
 * The diagnostic for `status`, the status a C ABI function returned;
 * `message` in place of the status's own, for one that knows more (why the
 * host failed), and `detail` the whole of that `message`, when it says less.
 */
export function call(status: number, message?: string | null, detail?: string | null): Diagnostic {
  const unknown = `the engine returned status ${status}, which this package does not know`;
  const [code, own] = CODES.get(status) ?? ['unknown_status', unknown];
  return of(code, message ?? own, detail);
}

/** An `error` diagnostic of this package's own, not from the engine's. */
export function of(code: string, message: string, detail: string | null = null): Diagnostic {
  return new Diagnostic({ code, severity: 'error', message, detail });
}

/**
 * The `error` diagnostic that says the sentence `say` makes of `text`, the
 * caller's or the system's: of `text` quoted in `message`, and of all of it in
 * `detail` when that is another sentence.
 */
export function quoting(code: string, text: string, say: (text: string) => string): Diagnostic {
  const message = say(quoted.of(text));
  const whole = say(text).toWellFormed();
  return of(code, message, whole === message ? null : whole);
}
