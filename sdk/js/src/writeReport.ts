/**
 * Turns what a write session of the addon returned into a {@link Result}: the
 * status of its finish, the keys `ok`, `error`, `diagnostics`, `sheets`,
 * `stylesPart` and `carriedDiagnostics` of the result's JSON, and the workbook.
 * `stop` is not a key of the JSON: it is computed from the line of the first
 * error diagnostic. Not exported from the package.
 */

import * as engineDiagnostics from './engineDiagnostics.js';
import { get, list } from './engineDiagnostics.js';
import type { XlsxGraftError } from './errors.js';
import * as reportErrors from './reportErrors.js';
import { Result } from './result.js';
import * as statusDiagnostic from './statusDiagnostic.js';
import * as viewReport from './viewReport.js';
import type { Finished } from './writeHandle.js';
import {
  WriteOutput,
  WriteOutputSheet,
  WriteOutputStop,
  WriteOutputStylesPart,
} from './writeOutput.js';

type Json = Record<string, unknown>;

/**
 * The failed result of a status other than `XLSX_GRAFT_OK`, of a session that
 * was not made or not finished. `message` is why the host failed.
 *
 * Throws an {@link XlsxGraftError} for `XLSX_GRAFT_ERR_INVALID_ARG`, which only
 * a call this package built wrongly gets.
 */
export function notStarted(status: number, message?: string | null): Result<WriteOutput> {
  if (status === statusDiagnostic.INVALID_ARG) {
    throw reportErrors.bug(status);
  }
  return Result.failure([], statusDiagnostic.call(status, message));
}

/**
 * The result of a finished session: successful when the engine's `ok` is true,
 * with a {@link WriteOutput} whether it is or not. The value is `null` when the
 * status is not `XLSX_GRAFT_OK`, and when the result's JSON cannot be read (a
 * `diagnostics_unreadable` failure): JSON that lacks one of the keys this
 * function reads, or whose value has the wrong type for what is done with it.
 *
 * Throws as {@link notStarted} does.
 */
export function call(finished: Finished): Result<WriteOutput> {
  const { status, message, result, workbook } = finished;
  if (status !== statusDiagnostic.OK) {
    return notStarted(status, message);
  }
  // The addon sets `result` whenever the status is OK.
  return viewReport.call(
    { status, value: result as string },
    (report) =>
      new WriteOutput(
        // The addon sets `workbook` only for an ok result of a session in memory.
        workbook ?? null,
        list(report, 'sheets').map(sheet),
        stylesPart(get(report, 'stylesPart')),
        list(report, 'carriedDiagnostics').map(engineDiagnostics.diagnostic),
        stop(list(report, 'diagnostics'), finished),
      ),
  );
}

function sheet(record: Json): WriteOutputSheet {
  return new WriteOutputSheet(
    get(record, 'name'),
    get(record, 'added'),
    get(record, 'firstRow'),
    get(record, 'lastRow'),
    get(record, 'rowsOp'),
  );
}

function stylesPart(record: Json | null): WriteOutputStylesPart | null {
  if (record === null) {
    return null;
  }
  return new WriteOutputStylesPart(get(record, 'cellFormats'), get(record, 'cellFormatsAdded'));
}

// The call that wrote the line of the first error diagnostic. `null` when there
// is no error diagnostic, when it has no line, and when `callAt` knows no call
// for the line.
function stop(diagnostics: Json[], { callAt }: Finished): WriteOutputStop | null {
  const error = diagnostics.find((record) => record.severity === 'error');
  if (error === undefined) {
    return null;
  }
  const location = get<Json>(error, 'location');
  if (!Object.hasOwn(location, 'line')) {
    return null;
  }
  const call = callAt(location.line as number);
  return call === null ? null : new WriteOutputStop(call, null);
}
