/**
 * Turns what a write session of the addon returned into a {@link Result}. Not
 * exported from the package.
 */

import type { AddonFinished } from './addon.js';
import { XlsxGraftError } from './errors.js';
import { Result } from './result.js';
import * as statusDiagnostic from './statusDiagnostic.js';
import * as viewReport from './viewReport.js';
import { WriteOutput } from './writeOutput.js';

/**
 * The failed result of a status other than `XLSX_GRAFT_OK`, of a session that
 * was not made or not finished. `message` is why the host failed.
 *
 * Throws an {@link XlsxGraftError} for `XLSX_GRAFT_ERR_INVALID_ARG`, which only
 * a call this package built wrongly gets.
 */
export function notStarted(status: number, message?: string | null): Result<WriteOutput> {
  if (status === statusDiagnostic.INVALID_ARG) {
    throw new XlsxGraftError(
      `the engine refused a call this package built (status ${status}): a bug of the package`,
    );
  }
  return Result.failure([], statusDiagnostic.call(status, message));
}

/**
 * The result of a finished session: successful when the engine's `ok` is true,
 * with a {@link WriteOutput} whether it is or not. The value is `null` when the
 * status is not `XLSX_GRAFT_OK`, and when the result's JSON cannot be read (a
 * `diagnostics_unreadable` failure).
 */
export function call({ status, message, result, workbook }: AddonFinished): Result<WriteOutput> {
  if (status !== statusDiagnostic.OK) {
    return notStarted(status, message);
  }
  // The addon sets `result` whenever the status is OK.
  return viewReport.call(
    { status, value: result as string },
    () => new WriteOutput(workbook ?? null, [], null, [], null),
  );
}
