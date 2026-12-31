/**
 * Turns what a write session of the addon returned into a {@link Result}: the
 * status of its finish, the keys `ok`, `error`, `diagnostics`, `sheets`,
 * `stylesPart` and `carriedDiagnostics` of the result's JSON, and the workbook.
 * `stop` is not a key of the JSON: it is computed from the line and the pointer
 * of the first error diagnostic. Not exported from the package.
 */

import * as engineDiagnostics from './engineDiagnostics.js';
import type { XlsxGraftError } from './errors.js';
import {
  bool,
  type JsonObject,
  list,
  number,
  object,
  optional,
  orNull,
  text,
} from './jsonRecord.js';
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

/** A pointer to a row of an op or to a value under it; the group is the row's number. */
const ROWS_POINTER = /^\/rows\/([0-9]+)(?:\/.*)?$/s;

/**
 * The failed result of a status other than `XLSX_GRAFT_OK`, of a session that
 * was not made or not finished. `message` is why the host failed, and `detail`
 * the whole of it when `message` says less.
 *
 * Throws an {@link XlsxGraftError} for `XLSX_GRAFT_ERR_INVALID_ARG`, which only
 * a call this package built wrongly gets.
 */
export function notStarted(
  status: number,
  message?: string | null,
  detail?: string | null,
): Result<WriteOutput> {
  if (status === statusDiagnostic.INVALID_ARG) {
    throw reportErrors.bug(status);
  }
  return Result.failure([], statusDiagnostic.call(status, message, detail));
}

/**
 * The result of a finished session: successful when the engine's `ok` is true and
 * its `error` is null, with a {@link WriteOutput} whether it is or not. The value
 * is `null` when the status is not `XLSX_GRAFT_OK`, and when the result's JSON
 * cannot be read (a `diagnostics_unreadable` failure): JSON that lacks a key the
 * engine always writes, or that has a value of another type for a key this
 * function reads (a `pointer` that is not a string is taken as one that points at
 * no row).
 *
 * Throws as {@link notStarted} does.
 */
export function call(finished: Finished): Result<WriteOutput> {
  const { status, message, detail, result, workbook } = finished;
  if (status !== statusDiagnostic.OK) {
    return notStarted(status, message, detail);
  }
  // The addon sets `result` whenever the status is OK.
  return viewReport.call(
    { status, value: result as string },
    (report) =>
      new WriteOutput(
        // The addon sets `workbook` only for an ok result of a session in memory.
        workbook ?? null,
        list(report, 'sheets').map(sheet),
        stylesPart(orNull(report, 'stylesPart', object)),
        list(report, 'carriedDiagnostics').map(engineDiagnostics.diagnostic),
        stop(list(report, 'diagnostics'), finished),
      ),
  );
}

function sheet(record: JsonObject): WriteOutputSheet {
  return new WriteOutputSheet(
    text(record, 'name'),
    bool(record, 'added'),
    orNull(record, 'firstRow', number),
    orNull(record, 'lastRow', number),
    orNull(record, 'rowsOp', text),
  );
}

function stylesPart(record: JsonObject | null): WriteOutputStylesPart | null {
  if (record === null) {
    return null;
  }
  return new WriteOutputStylesPart(
    number(record, 'cellFormats'),
    number(record, 'cellFormatsAdded'),
  );
}

// The call that wrote the line of the first error diagnostic, and the element of
// its rows the diagnostic points at. `null` when there is no error diagnostic,
// when it has no line, and when `callAt` knows no call for the line.
function stop(
  diagnostics: JsonObject[],
  { callAt, firstItemAt }: Finished,
): WriteOutputStop | null {
  const error = diagnostics.find((record) => record.severity === 'error');
  if (error === undefined) {
    return null;
  }
  const location = object(error, 'location');
  const line = optional(location, 'line', number);
  if (line === undefined) {
    return null;
  }
  const call = callAt(line);
  return call === null
    ? null
    : new WriteOutputStop(call, item(location.pointer, firstItemAt(line)));
}

// The element of the rows of the call at `pointer`, in a line whose first row is
// the element `firstItem`. `null` for a line of no rows and for a pointer that
// is not at a row or under one.
function item(pointer: unknown, firstItem: number | null): number | null {
  if (firstItem === null || typeof pointer !== 'string') {
    return null;
  }
  const row = ROWS_POINTER.exec(pointer);
  return row === null ? null : firstItem + Number(row[1]);
}
