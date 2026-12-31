/**
 * Reads the JSON the addon's `book.diagnostics()` gives,
 * `{"has_errors": B, "error": E, "diagnostics": [...]}`.
 */

import { Diagnostic } from './diagnostic.js';
import { bool, field, type JsonObject, list, object, orNull, parse, text } from './jsonRecord.js';
import * as statusDiagnostic from './statusDiagnostic.js';

/**
 * What the book said: whether a diagnostic is an error, its first failure,
 * and its diagnostics.
 */
export interface Report {
  hasErrors: boolean;
  error: Diagnostic | null;
  diagnostics: readonly Diagnostic[];
}

/** What a book whose diagnostics could not be read reports: nothing. */
export const UNREAD: Report = Object.freeze({ hasErrors: false, error: null, diagnostics: [] });

/** Throws a SyntaxError or a TypeError for JSON not of that shape. */
export function call(json: string): Report {
  const report = parse(json);
  return {
    hasErrors: bool(report, 'has_errors'),
    error: failure(report),
    diagnostics: list(report, 'diagnostics').map(diagnostic),
  };
}

/**
 * A {@link Diagnostic} from one record of a `diagnostics` array, which every
 * host prints in the same form. Throws a TypeError for a record that is not one.
 */
export function diagnostic(record: JsonObject): Diagnostic {
  // Diagnostic checks the type of the last four.
  return new Diagnostic({
    code: text(record, 'code'),
    severity: text(record, 'severity'),
    message: text(record, 'message'),
    args: field(record, 'args') as JsonObject,
    location: field(record, 'location') as JsonObject,
    decidedBy: field(record, 'decidedBy') as JsonObject | null,
    fix: field(record, 'fix') as JsonObject | null,
  });
}

/**
 * The `error` of `report`: null, or an object with a code, a message and a
 * detail that is a string or null. Throws a TypeError for a value that is not
 * one.
 */
export function failure(report: JsonObject): Diagnostic | null {
  const error = orNull(report, 'error', object);
  return (
    error &&
    statusDiagnostic.of(text(error, 'code'), text(error, 'message'), orNull(error, 'detail', text))
  );
}
