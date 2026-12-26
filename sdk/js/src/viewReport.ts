/**
 * Turns what the addon's view functions returned into a {@link Result}: the
 * outcome's status and, for `XLSX_GRAFT_OK`, the view's JSON
 * `{"ok", "error", "diagnostics", ...}` followed by the keys of what the view
 * shows. `writeReport` reads the JSON of a write session, which has the same
 * three keys, with it too.
 */

import type { Outcome } from './addon.js';
import * as engineDiagnostics from './engineDiagnostics.js';
import type { XlsxGraftError } from './errors.js';
import * as jsonRecord from './jsonRecord.js';
import * as reportErrors from './reportErrors.js';
import { Result } from './result.js';
import * as statusDiagnostic from './statusDiagnostic.js';

const NO_REASON = `the engine refused a value of the options (status ${statusDiagnostic.REQUEST_INVALID}) and gave no reason`;

/**
 * A successful result when the engine's `ok` is true and its `error` is null. It
 * holds the value whether it is successful or not; the value is `null` only when
 * the package failed to get one (a status other than `XLSX_GRAFT_OK`, or JSON it
 * cannot read: a failure whose `error` is `diagnostics_unreadable`). `content`
 * reads the other keys into the value: `viewContent.tree`, `viewContent.grid` or
 * the function `writeReport` gives.
 *
 * Throws a RangeError, with the engine's message, for
 * `XLSX_GRAFT_ERR_REQUEST_INVALID`, and an {@link XlsxGraftError} for
 * `XLSX_GRAFT_ERR_INVALID_ARG`, which only a call this package built wrongly
 * gets.
 */
export function call<T>(outcome: Outcome, content: (view: jsonRecord.JsonObject) => T): Result<T> {
  if (outcome.status === statusDiagnostic.OK) {
    // The addon sets `value` whenever the status is OK (engine/napi/src/call.rs).
    return parsed(outcome.value as string, content);
  }
  if (outcome.status === statusDiagnostic.REQUEST_INVALID) {
    throw new RangeError(outcome.message || NO_REASON);
  }
  if (outcome.status === statusDiagnostic.INVALID_ARG) {
    throw reportErrors.bug(outcome.status);
  }
  return Result.failure([], statusDiagnostic.call(outcome.status));
}

function parsed<T>(json: string, content: (view: jsonRecord.JsonObject) => T): Result<T> {
  try {
    const view = jsonRecord.parse(json);
    const value = content(view);
    const diagnostics = jsonRecord.list(view, 'diagnostics').map(engineDiagnostics.diagnostic);
    const ok = jsonRecord.bool(view, 'ok');
    const error = engineDiagnostics.failure(view);
    if (ok && error === null) {
      return Result.ok(value, diagnostics);
    }
    return Result.failure(diagnostics, error, value);
  } catch (error) {
    return Result.failure([], reportErrors.unreadable(error));
  }
}
