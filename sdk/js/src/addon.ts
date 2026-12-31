/**
 * Finds and loads the engine's Node.js addon (`xlsx_graft.node`, built from
 * engine/napi). Node.js has no FFI on the lines this package supports, so it
 * loads an addon that links the C ABI in rather than the C ABI's library.
 *
 * Looked up in this order, and the first one set wins (a set path that does
 * not load throws rather than falls through):
 *
 * 1. the `XLSX_GRAFT_ADDON` environment variable
 * 2. the `path` option
 * 3. the addon of this platform's package, `@xlsx-graft/<os>-<cpu>[-gnu|-msvc]`
 *    (see {@link platformPackage}), which npm installs beside this package as
 *    one of its optional dependencies when the platform fits
 *
 * The environment comes first because where the engine lives is the
 * deployment's decision, and it has to be able to override application code.
 * Nothing here downloads anything.
 */

import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { LibraryNotFoundError } from './errors.js';
import * as opJson from './opJson.js';

export const ENV_VAR = 'XLSX_GRAFT_ADDON';

/**
 * The npm package that holds the addon of an operating system and processor,
 * or null for one no package is built for. Named as Node.js names them
 * (`process.platform`, `process.arch`), with the C library the Linux addon is
 * linked against and the toolchain of the Windows one, as the package's
 * `os`, `cpu` and `libc` fields select it.
 */
export function platformPackage(
  platform: string = process.platform,
  arch: string = process.arch,
): string | null {
  const cpu = arch === 'x64' || arch === 'arm64' ? arch : null;
  if (platform === 'linux' && cpu) return `@xlsx-graft/linux-${cpu}-gnu`;
  if (platform === 'darwin' && cpu) return `@xlsx-graft/darwin-${cpu}`;
  if (platform === 'win32' && cpu === 'x64') return '@xlsx-graft/win32-x64-msvc';
  return null;
}

const requireHere = createRequire(import.meta.url);

/**
 * The path of the addon in this platform's package, or null when the package
 * is not installed (npm skips an optional package that does not fit, and a
 * `--omit=optional` install leaves it out).
 */
export function packagedAddon(
  platformName: string | null = platformPackage(),
  resolveModule: (id: string) => string = (id) => requireHere.resolve(id),
): string | null {
  if (platformName === null) return null;
  try {
    return resolveModule(`${platformName}/xlsx_graft.node`);
  } catch {
    return null;
  }
}

/**
 * One call's result, as the addon returns it (`JsOutcome` in
 * engine/napi/src/shim.rs). `value` is set only when `status` is
 * `XLSX_GRAFT_OK`; otherwise the key is absent, as napi-rs leaves an object's
 * `None` field unset.
 */
export interface Outcome {
  status: number;
  value?: string;
  /**
   * Why the host failed or the engine refused a value, set only when `status`
   * is `XLSX_GRAFT_ERR_IO` or `XLSX_GRAFT_ERR_REQUEST_INVALID`.
   */
  message?: string;
  /** The whole of what `message` says, set only when `message` says less. */
  detail?: string;
}

/**
 * A workbook the addon opened (`Book` in engine/napi/src/shim.rs): `status`
 * first, and every handle call's status as the C ABI's header gives it.
 */
export interface AddonBook {
  readonly status: number;
  readonly message?: string | null;
  readonly detail?: string | null;
  sheets(): { status: number; sheets: { name: string; kind: string; state: string }[] };
  rows(index: number): AddonRows;
  rowsNamed(name: string): AddonRows;
  diagnostics(): Outcome;
  close(): void;
}

/** The rows of one sheet (`Rows` in engine/napi/src/shim.rs). */
export interface AddonRows {
  readonly status: number;
  nextRow(): {
    status: number;
    message?: string;
    detail?: string;
    row?: { number: number; cells: AddonCell[] };
  };
  close(): void;
}

/**
 * One cell (`JsCell` in engine/napi/src/shim.rs): its type, as
 * `read --format json` names it or `unknown`, and the fields that type sets.
 */
export interface AddonCell {
  type: string;
  text?: string;
  number?: number;
  boolean?: boolean;
  date?: number[];
  time?: number[];
  milliseconds?: number;
}

/**
 * A write session the addon started (`Write` in engine/napi/src/shim/write.rs):
 * `status` first, then `send` for each chunk of the ops, then `finish`.
 */
export interface AddonWrite {
  readonly status: number;
  /** Why the host failed, when `status` is `XLSX_GRAFT_ERR_IO`. */
  readonly message?: string | null;
  readonly detail?: string | null;
  send(chunk: Buffer): number;
  /** Ends the ops and closes the session. */
  finish(): AddonFinished;
  /** Closes the session; one not finished saves nothing. */
  close(): void;
}

/** What finishing a write session returned. */
export interface AddonFinished {
  status: number;
  message?: string;
  detail?: string;
  /** The result's JSON, set only when `status` is `XLSX_GRAFT_OK`. */
  result?: string;
  /** The workbook of a session in memory whose result is ok. */
  workbook?: Buffer;
}

/** The addon's exports, as this package calls them. Written by hand. */
export interface Addon {
  version(): Outcome;
  /**
   * Verifies the workbook at `path`; `options` is the JSON
   * `{"policy": ..., "rules": ...}`. The outcome's `value` is the result's JSON.
   */
  verifyPath(path: string, options: string): Outcome;
  /** As `verifyPath`, the workbook being `data`, read in place for the call. */
  verifyBytes(data: Buffer, options: string): Outcome;
  /** Shows the parts of the workbook at `path`; `options` is `{}` or empty text. The outcome's `value` is the view's JSON. */
  treePath(path: string, options: string): Outcome;
  /** As `treePath`, the workbook being `data`, read in place for the call. */
  treeBytes(data: Buffer, options: string): Outcome;
  /**
   * Shows the cells of one sheet of the workbook at `path`; `options` is the
   * JSON `{"sheet", "sheetIndex", "range", "maxRows", "maxColumns"}`, each key
   * optional. The outcome's `value` is the view's JSON.
   */
  describeSheetPath(path: string, options: string): Outcome;
  /** As `describeSheetPath`, the workbook being `data`, read in place for the call. */
  describeSheetBytes(data: Buffer, options: string): Outcome;
  /** Checks `policy`, the policy's JSON object alone; the outcome's `value` is the result's JSON. */
  checkPolicy(policy: string): Outcome;
  Book: {
    openPath(path: string): AddonBook;
    openBytes(data: Buffer): AddonBook;
  };
  Write: {
    /**
     * Starts a session over the workbook at `input` (`null` creates one) that
     * writes the file `output`; `options` is the JSON `{"policy": ...}`.
     */
    path(input: string | null, output: string, options: string): AddonWrite;
    /**
     * Starts a session over the workbook in the bytes `input` (`null` creates
     * one), which are copied; `finish` returns the workbook written as bytes.
     */
    bytes(input: Buffer | null, options: string): AddonWrite;
  };
}

/**
 * A function of the addon, by its name in it: `verifyPath`, or `Book.openPath`
 * for one of its classes and objects.
 */
export type AddonFunction = {
  [K in keyof Addon & string]: Addon[K] extends (...args: never[]) => unknown
    ? K
    : `${K}.${keyof Addon[K] & string}`;
}[keyof Addon & string];

/** What named an addon: `XLSX_GRAFT_ADDON`, the `addon` option or the platform's package. */
export type Source = 'environment' | 'option' | 'package';

/** The path of an addon and what named it. */
interface Choice {
  path: string;
  source: Source;
}

/** One loaded engine addon. */
export interface Loaded extends Choice {
  addon: Addon;
}

export interface OpenOptions {
  /** The `addon` option as the caller gave it; `null` and the empty string are none. */
  path?: string | null | undefined;
  /** The functions the caller calls besides `version`. */
  calls?: readonly AddonFunction[];
  env?: Readonly<Record<string, string | undefined>>;
  /** The addon the platform's package holds, or null for none. */
  packaged?: string | null;
}

/**
 * The addon `env` or `path` names, or the packaged copy.
 *
 * Throws a TypeError for a `path` that is not a string, also when `env` names an
 * addon, and {@link LibraryNotFoundError} when no addon is found, it cannot be
 * loaded, or it lacks `version` or one of `calls`.
 */
export function open({
  path,
  calls = [],
  env = process.env,
  packaged = packagedAddon(),
}: OpenOptions = {}): Loaded {
  if (path !== undefined && path !== null && typeof path !== 'string') {
    throw new TypeError(`\`addon\` is ${opJson.kind(path)}, not a string`);
  }
  const chosen = choose([
    ['environment', env[ENV_VAR]],
    ['option', path],
    ['package', packaged],
  ]);
  if (chosen === null) {
    throw new LibraryNotFoundError(installHint('no engine addon was found'));
  }

  const addon = load(chosen);
  const lacking = ['version', ...calls].filter((name) => !exportsFunction(addon, name));
  if (lacking.length > 0) {
    const names = OR.format(lacking.map((name) => `\`${name}\``));
    throw new LibraryNotFoundError(unusable(chosen, `exports no ${names}`));
  }
  return { ...chosen, addon };
}

// The first way that is set. An empty value counts as unset, as it does for the
// other SDKs.
function choose(ways: readonly [Source, string | null | undefined][]): Choice | null {
  for (const [source, path] of ways) {
    if (path) return { source, path };
  }
  return null;
}

const OR = new Intl.ListFormat('en', { type: 'disjunction' });

// Whether `addon`, which is whatever the file exports, has the function `name`
// (an {@link AddonFunction}).
function exportsFunction(addon: unknown, name: string): boolean {
  let value = addon;
  for (const key of name.split('.')) {
    value = (value as Record<string, unknown> | null | undefined)?.[key];
  }
  return typeof value === 'function';
}

// The message for a chosen addon this package cannot use: what named it, and
// how to set that right.
function unusable({ path, source }: Choice, problem: string): string {
  return `${path} ${problem}; ${REMEDIES[source]()}`;
}

const SET_IT =
  'Set it to the path of an xlsx_graft.node addon of the same version as this package, ' +
  'built for this system';

const REMEDIES: Readonly<Record<Source, () => string>> = {
  environment: () =>
    `${ENV_VAR} names it, and wins over the \`addon\` option and the installed package. ` +
    `${SET_IT}, or unset it to use the \`addon\` option or the installed package`,
  option: () => `the \`addon\` option names it. ${SET_IT}`,
  package: () =>
    `it is the addon of the installed ${platformPackage()}. ` +
    'Reinstall that package at the same version as this one, or, when this system cannot load it, ' +
    `set ${ENV_VAR} or the \`addon\` option to the path of an addon of that version built for ` +
    'this system',
};

// Resolved against the working directory, as a path a user types is; the
// require() is anchored at this module and would resolve a relative path
// against it. Never unloaded: Node.js cannot unload an addon.
function load(chosen: Choice): Addon {
  try {
    return createRequire(import.meta.url)(resolve(chosen.path)) as Addon;
  } catch (error) {
    // The error of Node.js is last, as its "Require stack" takes many lines.
    throw new LibraryNotFoundError(`${unusable(chosen, 'could not be loaded')}.\n\n${error}`);
  }
}

function installHint(reason: string): string {
  const platformName = platformPackage();
  const own = platformName
    ? `install ${platformName}, which npm installs with this package unless optional packages are omitted`
    : `no package is built for ${process.platform} ${process.arch}`;
  return (
    `${reason}.\n\n` +
    'This package never downloads the engine. Point it at one of these ways:\n' +
    `  * set ${ENV_VAR} to the path of an xlsx_graft.node addon\n` +
    '  * give the path as the `addon` option: { addon: "/path/to/xlsx_graft.node" }\n' +
    `  * ${own}`
  );
}
