/**
 * Node.js bindings for xlsx-graft, an engine that reads, verifies, creates and
 * edits xlsx workbooks.
 *
 * The engine is a Node.js addon that links its C ABI in; nothing here
 * reimplements it. Calls return a {@link Result} rather than throwing. What
 * throws is a setup with no engine addon in it ({@link LibraryNotFoundError}),
 * a policy the engine does not take ({@link PolicyInvalidError}), and a mistake
 * in the caller's code, such as a book or a write session used after its
 * callback ({@link ClosedError}). A value the engine refuses in a sheet request
 * throws a RangeError.
 *
 * {@link Writer} creates and edits workbooks.
 *
 * @example
 * ```ts
 * const result = XlsxReader.open('book.xlsx', (book) => {
 *   for (const row of book.sheet().rows()) {
 *     console.log(row.number, row.values);
 *   }
 * });
 * if (result.error) {
 *   console.error(result.error.message);
 * }
 * ```
 *
 * @module
 */

import { open } from './addon.js';
import * as optionKeys from './optionKeys.js';
import type { Result } from './result.js';
import * as versionCall from './versionCall.js';

export { AsyncWriteSession } from './asyncWriteSession.js';
export { Book, Sheet } from './book.js';
export { Cell } from './cell.js';
export { CalendarDate, CellError, TimeOfDay } from './cellClasses.js';
export { Diagnostic, type DiagnosticFields } from './diagnostic.js';
export {
  ClosedError,
  LibraryNotFoundError,
  PolicyInvalidError,
  XlsxGraftError,
} from './errors.js';
export { Grid, GridCell, GridRow, GridTruncated } from './grid.js';
export type { HyperlinkOptions } from './hyperlinkOptions.js';
export type { ProtectOptions } from './protectOptions.js';
export { Result } from './result.js';
export type { StyleFormat } from './styleFormat.js';
export type { TableOptions } from './tableOptions.js';
export { Tree, TreePart, TreeRelationship, TreeTarget } from './tree.js';
export {
  Row,
  SheetInfo,
  type SheetKind,
  type SheetState,
  type Value,
} from './values.js';
export { Verifier, type VerifierOptions } from './verifier.js';
export type { VerifyRules } from './verifyRules.js';
export { Viewer, type ViewerOptions } from './viewer.js';
export type { SheetRequest } from './viewOptions.js';
export type { WriteBuild } from './writeBuild.js';
export type { WriteCreateOptions, WriteOpenOptions } from './writeOptions.js';
export {
  WriteOutput,
  WriteOutputSheet,
  WriteOutputStop,
  WriteOutputStylesPart,
} from './writeOutput.js';
export { Writer } from './writer.js';
export type { WriterOptions } from './writerSetup.js';
export { WriteSession } from './writeSession.js';
export type { CellValue, TaggedCell, WriteRow } from './writeValues.js';
export { type Read, type ReaderOptions, XlsxReader } from './xlsxReader.js';

export interface VersionOptions {
  /** The engine addon's path, used when `XLSX_GRAFT_ADDON` is not set; `null` is as if left out. */
  addon?: string | null;
}

/** The keys of {@link VersionOptions}. */
const VERSION_KEYS: readonly (keyof VersionOptions)[] = ['addon'];

/**
 * The engine's version, such as `"0.0.0"`, on success.
 *
 * Throws a {@link LibraryNotFoundError} when no engine addon is found, it cannot
 * be loaded, or it exports no `version`, and, before it looks for one, a TypeError
 * for `options` that are not a plain object (for example a `Map`), for a key of
 * `options` that is not an option and for an `addon` that is not a string.
 */
export function version(options: VersionOptions = {}): Result<string> {
  optionKeys.check(options, VERSION_KEYS, 'options');
  return versionCall.call(open({ path: options.addon }).addon);
}
