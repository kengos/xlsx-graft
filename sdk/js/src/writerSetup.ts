/** Loads the engine addon of a `Writer` and checks its policy. Not exported from the package. */

import { type Addon, open as openAddon } from './addon.js';
import { LibraryNotFoundError } from './errors.js';
import * as policyJson from './policyJson.js';
import * as rowsOpLines from './rowsOpLines.js';

export interface WriterOptions {
  /** The host's policy, as for a `Verifier`; copied as JSON when the writer is made. */
  policy?: Readonly<Record<string, unknown>> | null;
  /** The engine addon's path, used when `XLSX_GRAFT_ADDON` is not set. */
  addon?: string;
}

/**
 * The addon, the options of each session (the JSON `{"policy": ...}` of the
 * policy the engine accepted) and the most bytes of an op line of more than one
 * row under that policy.
 *
 * Throws a `LibraryNotFoundError` when no engine addon is found, it cannot be
 * loaded, or it exports no `Write` or `checkPolicy`, and as
 * {@link policyJson.checked} does.
 */
export function call(
  policy: Readonly<Record<string, unknown>> | null | undefined,
  path: string | undefined,
): { addon: Addon; options: string; lineBytes: number } {
  const addon = openAddon({ path }).addon;
  if (
    typeof addon.Write?.path !== 'function' ||
    typeof addon.Write.bytes !== 'function' ||
    typeof addon.checkPolicy !== 'function'
  ) {
    throw new LibraryNotFoundError('the engine addon exports no `Write` or `checkPolicy`');
  }
  const json = policyJson.checked(addon, policy);
  return { addon, options: `{"policy":${json}}`, lineBytes: rowsOpLines.lineBytes(json) };
}
