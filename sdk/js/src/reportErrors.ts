/**
 * The errors that the reports (`verifyReport`, `viewReport`, `writeReport`)
 * make from what the engine returned. Not exported from the package.
 */

import type { Diagnostic } from './diagnostic.js';
import { XlsxGraftError } from './errors.js';
import * as quoted from './quoted.js';
import * as statusDiagnostic from './statusDiagnostic.js';

/**
 * The exception for `status`, `XLSX_GRAFT_ERR_INVALID_ARG`, which only a call
 * this package built wrongly gets.
 */
export function bug(status: number): XlsxGraftError {
  return new XlsxGraftError(
    `the engine refused a call this package built (status ${status}): a bug of the package`,
  );
}

/** The diagnostic for a result whose JSON could not be read; `error` is why. */
export function unreadable(error: unknown): Diagnostic {
  return statusDiagnostic.of(
    'diagnostics_unreadable',
    `the engine's result could not be read: ${quoted.of((error as Error).message)}`,
  );
}
