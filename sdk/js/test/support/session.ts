/** What the tests of the op methods of a write session share. */

import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  type Diagnostic,
  Result,
  WriteOutput,
  type WriteOutputSheet,
  type WriteOutputStop,
  WriteOutputStylesPart,
} from '../../src/index.js';

/** A path in a directory of its own. */
export function output(): string {
  return join(mkdtempSync(join(tmpdir(), 'xlsx-graft-')), 'out.xlsx');
}

/** The lines `ops` as they are sent, between the first line and the `save` line. */
export function lines(first: 'create' | 'open', ...ops: string[]): string {
  return [`{"op":"${first}"}`, ...ops, '{"op":"save"}'].map((line) => `${line}\n`).join('');
}

/** A successful result of a session that wrote a file, with no diagnostic. */
export function saved(
  sheets: WriteOutputSheet[],
  cellFormats = 1,
  cellFormatsAdded = 0,
): Result<WriteOutput> {
  const part = new WriteOutputStylesPart(cellFormats, cellFormatsAdded);
  return new Result(true, new WriteOutput(null, sheets, part, [], null), []);
}

/** A failed result: no workbook, sheet, styles part or carried diagnostic. */
export function failed(
  diagnostics: Diagnostic[],
  stop: WriteOutputStop | null,
): Result<WriteOutput> {
  return new Result(false, new WriteOutput(null, [], null, [], stop), diagnostics);
}
