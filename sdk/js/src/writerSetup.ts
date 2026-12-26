/**
 * Checks the options of a `Writer`, loads its engine addon and checks its
 * policy. Not exported from the package.
 */

import { type Addon, open as openAddon } from './addon.js';
import { LibraryNotFoundError } from './errors.js';
import * as optionKeys from './optionKeys.js';
import * as policyJson from './policyJson.js';
import * as rowsOpLines from './rowsOpLines.js';

export interface WriterOptions {
  /** The host's policy, as for a `Verifier`; copied as JSON when the writer is made. */
  policy?: Readonly<Record<string, unknown>> | null;
  /** The engine addon's path, used when `XLSX_GRAFT_ADDON` is not set; `null` is as if left out. */
  addon?: string | null;
}

/** The keys of {@link WriterOptions}. */
const KEYS: readonly (keyof WriterOptions)[] = ['policy', 'addon'];

/**
 * The addon, the options of each session (the JSON `{"policy": ...}` of the
 * policy the engine accepted) and the most bytes of an op line of more than one
 * row under that policy.
 *
 * Throws a TypeError for `options` that are not a plain object and for a key that
 * is not an option, and as {@link policyJson.json} does for the policy, then a
 * TypeError for an `addon` that is not a string, all before it looks for the
 * addon. Throws a `LibraryNotFoundError` when no engine addon is found, it cannot
 * be loaded, or it exports no `Write` or `checkPolicy`, and as
 * {@link policyJson.checked} does.
 */
export function call(options: WriterOptions): {
  addon: Addon;
  options: string;
  lineBytes: number;
} {
  optionKeys.check(options, KEYS, 'options');
  const { policy, addon: path } = options;
  const text = policyJson.json(policy);
  const addon = openAddon({ path }).addon;
  if (
    typeof addon.Write?.path !== 'function' ||
    typeof addon.Write.bytes !== 'function' ||
    typeof addon.checkPolicy !== 'function'
  ) {
    throw new LibraryNotFoundError('the engine addon exports no `Write` or `checkPolicy`');
  }
  const json = policyJson.checked(addon, text);
  return { addon, options: `{"policy":${json}}`, lineBytes: rowsOpLines.lineBytes(json) };
}
