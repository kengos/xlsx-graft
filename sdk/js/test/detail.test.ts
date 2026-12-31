/**
 * The `detail` of a diagnostic: the whole of what a `message` says in less,
 * from the engine's `error` and from the failures this package makes.
 */

import { mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { AddonBook, AddonRows } from '../src/addon.js';
import {
  type Diagnostic,
  type Result,
  Verifier,
  Viewer,
  Writer,
  XlsxReader,
} from '../src/index.js';
import * as reportErrors from '../src/reportErrors.js';
import * as statusDiagnostic from '../src/statusDiagnostic.js';
import * as versionCall from '../src/versionCall.js';
import * as viewReport from '../src/viewReport.js';
import * as writeReport from '../src/writeReport.js';
import { reading } from '../src/xlsxReader.js';
import { Zone } from '../src/zone.js';
import { output } from './support/session.js';
import * as workbook from './support/workbook.js';

const BYTES = workbook.xlsx(workbook.worksheet('Data'));
const NO_FILE = 'No such file or directory (os error 2)';

/** What `message` and `detail` of the `error` of `result` are. */
const said = (result: { error: Diagnostic | null }) => [
  result.error?.message,
  result.error?.detail,
];

/** A path of `length` characters to no file, each of its names short enough. */
const missing = (length: number): string => `/nowhere/${'x'.repeat(length - 9)}`;

const sentence = (path: string): string => `${path} could not be opened: ${NO_FILE}`;

// Each entry that takes a path, on a path of no file, and what it says of one.
const OPENS: [string, (path: string) => Result<unknown>, (path: string) => string][] = [
  ['XlsxReader.open', (path) => XlsxReader.open(path, () => 1), (path) => `${path}: ${NO_FILE}`],
  ['Verifier.verify', (path) => new Verifier().verify(path), sentence],
  ['Viewer.tree', (path) => new Viewer().tree(path), sentence],
  ['Viewer.describeSheet', (path) => new Viewer().describeSheet(path), sentence],
  ['Writer.open', (path) => new Writer().open(path, output(), () => {}), sentence],
];

describe.each(OPENS)('the error of %s for a file that cannot be opened', (_, open, say) => {
  it.each([
    ['short', missing(20)],
    ['of 200 characters', missing(200)],
  ])('is whole and has no detail for a path that is %s', (_, path) => {
    expect(said(open(path))).toEqual([say(path), null]);
  });

  it('cuts a path of 201 characters, and has the whole of it in detail', () => {
    const path = missing(201);

    expect(said(open(path))).toEqual([say(`${path.slice(0, 200)}…`), say(path)]);
  });

  it('leaves a line break out of the message, and keeps it in detail', () => {
    expect(said(open('/nowhere/a\nb'))).toEqual([say('/nowhere/ab'), say('/nowhere/a\nb')]);
  });

  it('has no detail of the failure before it', () => {
    open(missing(201));

    expect(said(open(missing(20)))).toEqual([say(missing(20)), null]);
  });
});

describe('the error of a write whose output is in no folder', () => {
  it('cuts what the system says, keeps the reason, and has the whole in detail', () => {
    const folder = `/nowhere/${'x'.repeat(201)}`;
    const start = 'writing the zip failed: ';

    const { error } = new Writer().create(`${folder}/out.xlsx`, (book) => book.addSheet('S'));

    // The system names a temporary file in the folder, of a random name.
    const system = error?.detail?.slice(start.length) ?? '';
    expect(system.startsWith(`${NO_FILE} at path "${folder}/.xlsx-graft-`)).toBe(true);
    expect(error?.detail).toBe(start + system);
    expect(error?.message).toBe(`${start}${system.slice(0, 200)}…`);
  });
});

describe('the error of a sheet that is not found', () => {
  const name = 'n'.repeat(201);
  const ENTRIES: [string, () => Result<unknown>][] = [
    [
      'XlsxReader',
      () => XlsxReader.openBytes(BYTES, (book) => [...book.sheet(name).rows()].length),
    ],
    ['Viewer', () => new Viewer().describeSheetBytes(BYTES, { sheet: name })],
  ];

  it.each(ENTRIES)('has the whole of a long name in detail, read by %s', (_, read) => {
    const { error } = read();

    expect([error?.code, error?.message, error?.detail]).toEqual([
      'sheet_not_found',
      `no sheet is named "${'n'.repeat(200)}…"`,
      `no sheet is named "${name}"`,
    ]);
  });
});

/** A book whose calls fail as `parts` says. */
function fake(parts: Partial<AddonBook>): AddonBook {
  const rows: AddonRows = { status: 0, nextRow: () => ({ status: 0 }), close: () => {} };
  return {
    status: 0,
    sheets: () => ({ status: 0, sheets: [] }),
    rows: () => rows,
    rowsNamed: () => rows,
    diagnostics: () => ({
      status: 0,
      value: JSON.stringify({ has_errors: false, error: null, diagnostics: [] }),
    }),
    close: () => {},
    ...parts,
  };
}

const UTC = new Zone('UTC');

/** Every row of the first sheet of `book`. */
const readAll = (book: AddonBook, zone = UTC) =>
  reading(book, zone, (opened) => [...opened.sheet().rows()]);

/** A book whose first sheet has one row, of one cell. */
function oneCell(cell: ReturnType<AddonRows['nextRow']>['row']): AddonBook {
  const rows: AddonRows = {
    status: 0,
    nextRow: () => ({ status: 0, ...(cell && { row: cell }) }),
    close: () => {},
  };
  return fake({ rows: () => rows });
}

describe('a status of the addon with a detail', () => {
  const failed = { status: 3, message: 'short', detail: 'the whole' };

  it('is the detail of the error of an open', () => {
    expect(said(reading(fake(failed), UTC, () => 1))).toEqual(['short', 'the whole']);
  });

  it('is the detail of the error of a row', () => {
    const rows: AddonRows = { status: 0, nextRow: () => failed, close: () => {} };

    expect(said(readAll(fake({ rows: () => rows })))).toEqual(['short', 'the whole']);
  });

  it('is the detail of the error of the diagnostics', () => {
    const result = reading(fake({ diagnostics: () => failed }), UTC, () => 1);

    expect(said(result)).toEqual(['short', 'the whole']);
  });

  it('is the detail of the error of a write session that was not made or finished', () => {
    const unfinished = { ...failed, callAt: () => null, firstItemAt: () => null };

    expect(said(writeReport.notStarted(3, 'short', 'the whole'))).toEqual(['short', 'the whole']);
    expect(said(writeReport.call(unfinished))).toEqual(['short', 'the whole']);
  });

  it('is null when the addon leaves it out', () => {
    expect(said(writeReport.notStarted(3, 'short'))).toEqual(['short', null]);
    expect(statusDiagnostic.call(3, 'short', undefined).detail).toBeNull();
  });

  it('is null for a status whose message is this package’s own', () => {
    expect(statusDiagnostic.call(2).detail).toBeNull();
    expect(versionCall.call({ version: () => ({ status: 2 }) }).diagnostics[0]?.detail).toBeNull();
    expect(viewReport.call({ status: 2 }, () => 1).error?.detail).toBeNull();
  });
});

describe('statusDiagnostic.quoting', () => {
  const say = (text: string) => `${text} failed: a reason`;
  const of = (text: string) => {
    const { message, detail } = statusDiagnostic.quoting('io', text, say);
    return [message, detail];
  };

  it.each([
    ['short', 'a'],
    ['of 200 characters', 'x'.repeat(200)],
  ])('has no detail for a text that is %s', (_, text) => {
    expect(of(text)).toEqual([say(text), null]);
  });

  it.each<[string, string, string]>([
    ['of 201 characters', 'x'.repeat(201), `${'x'.repeat(200)}...`],
    ['with a line break', 'a\nb', 'a b'],
  ])('has the whole sentence in detail for a text %s', (_, text, shown) => {
    expect(of(text)).toEqual([say(shown), say(text)]);
  });

  it('has U+FFFD in detail for a lone surrogate', () => {
    expect(of('a\uD800b')).toEqual([say('a b'), say('a\uFFFDb')]);
  });

  it('is a message of one line, and whole when it has no detail', () => {
    const parts = ['a', ' ', '\n', '\r', '\u0000', '\u2028', '\u2029', '😀', '\uD800', 'é'];
    let seed = 1;
    const next = (below: number) => {
      seed = (seed * 48271) % 2147483647;
      return seed % below;
    };
    for (let i = 0; i < 2000; i++) {
      const text = Array.from(
        { length: next(300) },
        () => parts[next(i % 2 ? 2 : parts.length)],
      ).join('');

      const { message, detail } = statusDiagnostic.quoting('io', text, say);

      expect(message).not.toMatch(/[\n\r\u2028\u2029]/);
      expect(detail ?? message).toBe(say(text).toWellFormed());
      expect(detail).not.toBe(message);
    }
  });
});

describe('a file this package cannot read', () => {
  const directory = mkdtempSync(join(tmpdir(), 'xlsx-graft-'));

  // What Node.js says of `path`, which it cannot read.
  function words(path: string): string {
    try {
      readFileSync(path);
    } catch (error) {
      return (error as Error).message;
    }
    throw new Error(`${path} was read`);
  }

  // A lone surrogate, so that the package reads the file itself.
  const verify = (path: string) => new Verifier().verify(path);
  const say = (text: string) => `the file could not be read: ${text}`;

  /** A path under `directory` of which Node.js says `length` characters. */
  function saying(length: number): string {
    const start = join(directory, '\uD800');
    return start + 'x'.repeat(length - words(start).length);
  }

  it.each([150, 200])('is said whole when Node.js says %d characters', (length) => {
    const path = saying(length);

    expect(words(path)).toHaveLength(length);
    expect(said(verify(path))).toEqual([say(words(path)), null]);
  });

  it('is cut at 200 characters, and whole in detail', () => {
    const path = saying(201);

    expect(said(verify(path))).toEqual([say(`${words(path).slice(0, 200)}...`), say(words(path))]);
  });

  it('is on one line, and as it is in detail', () => {
    const path = join(directory, '\uD800a\nb');

    expect(said(verify(path))).toEqual([say(words(path).replace('\n', ' ')), say(words(path))]);
  });
});

describe('a date-time the zone cannot place', () => {
  const cell = { type: 'datetime', date: [2024, 3, 10], time: [2, 30, 0, 0] };
  const book = () => oneCell({ number: 7, cells: [cell] });
  // Intl takes no long name of a zone, so the zone is made up.
  const zone = (name: string) => ({ name, place: () => 'skipped' }) as unknown as Zone;
  const say = (name: string) =>
    `row 7: 2024-03-10 02:30:00.000 cannot be placed in ${name}: its daylight saving skips it`;

  it('has no detail for the name of a zone that is short', () => {
    expect(said(readAll(book(), zone('America/New_York')))).toEqual([
      say('"America/New_York"'),
      null,
    ]);
  });

  it('cuts a long name, and has the row and the whole name in detail', () => {
    const name = 'z'.repeat(300);

    expect(said(readAll(book(), zone(name)))).toEqual([
      say(`"${'z'.repeat(199)}...`),
      say(`"${name}"`),
    ]);
  });
});

describe('what comes from the engine’s output', () => {
  const long = 'y'.repeat(300);

  it('cuts the type of a value, and has no detail', () => {
    const book = oneCell({ number: 2, cells: [{ type: `a\n${long}` }] });

    expect(said(readAll(book))).toEqual([
      `row 2: the engine returned a value of type a ${'y'.repeat(198)}..., ` +
        'which this package does not know',
      null,
    ]);
  });

  it('cuts why diagnostics cannot be read, and has no detail', () => {
    const book = fake({ diagnostics: () => ({ status: 0, value: JSON.stringify(long) }) });

    expect(said(reading(book, UTC, () => 1))).toEqual([
      `the engine's diagnostics could not be read: "${'y'.repeat(199)}...`,
      null,
    ]);
  });

  it('cuts why a result cannot be read, and has no detail', () => {
    const error = reportErrors.unreadable(new Error(`a\n${long}`));

    expect([error.message, error.detail]).toEqual([
      `the engine's result could not be read: a ${'y'.repeat(198)}...`,
      null,
    ]);
  });
});
