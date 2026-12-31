// The type of each value of the engine's JSON, seen from the public entries. The
// addon answers with the bytes it is given as the workbook, so each call reads
// the JSON a test writes.

import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { type Result, Verifier, Viewer, Writer, XlsxReader } from '../src/index.js';
import { addonFile } from './support/brokenAddon.js';

type Json = Record<string, unknown>;
type Path = readonly (string | number)[];

const ECHO = `
  const echo = (data) => ({ status: 0, value: data.toString() });
  const fine = '{"ok":true,"error":null,"diagnostics":[]}';
  module.exports = {
    version: () => ({ status: 0, value: '0.0.0' }),
    checkPolicy: () => ({ status: 0, value: fine }),
    verifyPath: echo,
    verifyBytes: echo,
    treePath: echo,
    treeBytes: echo,
    describeSheetPath: echo,
    describeSheetBytes: echo,
    Book: {
      openPath() {},
      openBytes: (data) => ({ status: 0, diagnostics: () => echo(data), close() {} }),
    },
    Write: {
      path() {},
      bytes: (data) => ({
        status: 0,
        send: () => 3,
        finish: () => ({ status: 0, result: data.toString() }),
        close() {},
      }),
    },
  };
`;

/** Every key of a diagnostic, for the line of the first op of a session. */
const DIAGNOSTIC = {
  code: 'c',
  severity: 'error',
  message: 'm',
  args: {},
  location: { line: 2, pointer: '/rows/1' },
  decidedBy: null,
  fix: null,
};

const HEAD = {
  ok: false,
  error: { code: 'io', message: 'e', detail: null },
  diagnostics: [DIAGNOSTIC],
};

const RELATIONSHIP = { id: 'rId1', type: 'urn:t', target: { part: '/a' } };

const TREE = {
  ...HEAD,
  complete: true,
  relationshipsKnown: true,
  relationships: [RELATIONSHIP],
  parts: [
    {
      name: '/a',
      contentType: 'text/xml',
      contentTypeKnown: true,
      size: 2,
      compressedSize: 1,
      readable: true,
      referenced: true,
      relationshipsKnown: true,
      relationships: [RELATIONSHIP],
    },
  ],
};

const GRID = {
  ...HEAD,
  sheet: { index: 0, name: 'S', kind: 'worksheet', state: 'visible' },
  dimension: 'A1',
  used: 'A1',
  shown: 'A1',
  truncated: { rows: false, columns: false, merges: false },
  complete: true,
  rows: [{ row: 1, cells: [{ ref: 'A1', type: 'string', value: 'v', truncated: true }] }],
  merges: ['A1:B1', 'C1:D1'],
};

const OUTPUT = {
  ...HEAD,
  sheets: [{ name: 'S', added: true, firstRow: 1, lastRow: 2, rowsOp: 'appendRows' }],
  stylesPart: { cellFormats: 2, cellFormatsAdded: 1 },
  carriedDiagnostics: [DIAGNOSTIC],
};

const BOOK = {
  has_errors: true,
  error: { code: 'io', message: 'e', detail: null },
  diagnostics: [DIAGNOSTIC],
};

beforeAll(() => {
  vi.stubEnv('XLSX_GRAFT_ADDON', addonFile(ECHO));
});
afterAll(() => {
  vi.unstubAllEnvs();
});

const ENTRIES = {
  'Verifier.verifyBytes': (data: Buffer) => new Verifier().verifyBytes(data),
  'Viewer.treeBytes': (data: Buffer) => new Viewer().treeBytes(data),
  'Viewer.describeSheetBytes': (data: Buffer) => new Viewer().describeSheetBytes(data),
  'Writer.openBytes': (data: Buffer) => new Writer().openBytes(data, (book) => book.addSheet('S')),
  'XlsxReader.openBytes': (data: Buffer) => XlsxReader.openBytes(data, () => 1),
} satisfies Record<string, (data: Buffer) => Result<unknown>>;
type Entry = keyof typeof ENTRIES;

const WHOLE: Record<Entry, Json> = {
  'Verifier.verifyBytes': HEAD,
  'Viewer.treeBytes': TREE,
  'Viewer.describeSheetBytes': GRID,
  'Writer.openBytes': OUTPUT,
  'XlsxReader.openBytes': BOOK,
};

/** What `entry` returns for the JSON `json`. */
function read(entry: Entry, json: unknown): Result<unknown> {
  return ENTRIES[entry](Buffer.from(JSON.stringify(json)));
}

/** The keys whose value the result does not give as it is in the JSON. */
const CHANGED = new Set(['ok', 'has_errors', 'kind', 'state', 'line']);

/** A copy of `whole` with `value` at `path`; `undefined` is a key that is not written. */
function having(whole: unknown, path: Path, value: unknown): unknown {
  const copy = structuredClone(whole);
  const parent = path.slice(0, -1).reduce((at, key) => (at as Json)[key] as unknown, copy);
  (parent as Json)[path.at(-1) as string] = value;
  return copy;
}

const VALUES = {
  string: ['a', ''],
  number: [7, 0, 1.5, 2 ** 60],
  boolean: [true, false],
  null: [null],
  absent: [undefined],
  other: [{}, []],
} as const;
type Kind = keyof typeof VALUES;

const NOT: Record<string, string> = {
  string: 'is not a string',
  number: 'is not a number',
  boolean: 'is not a boolean',
  'string number boolean': 'is not a string, a number or a boolean',
};

/** The keys of an entry, each with the kinds it may be; the first are what the message names. */
type Keys = [Entry, Path, Kind[]];

const ERROR: [Path, Kind[]][] = [
  [['error', 'code'], ['string']],
  [['error', 'message'], ['string']],
];

function diagnosticAt(...at: Path): [Path, Kind[]][] {
  return ['code', 'severity', 'message'].map((key) => [[...at, key], ['string']]);
}

function relationshipAt(...at: Path): [Path, Kind[]][] {
  return ['id', 'type'].map((key) => [[...at, key], ['string']]);
}

function keys(entry: Entry, ...of: [Path, Kind[]][]): Keys[] {
  return of.map(([path, kinds]) => [entry, path, kinds]);
}

const PART: Path = ['parts', 0];
const CELL: Path = ['rows', 0, 'cells', 0];
const SHEET: Path = ['sheets', 0];

const KEYS: Keys[] = [
  ...keys('XlsxReader.openBytes', [['has_errors'], ['boolean']], ...ERROR),
  ...keys('XlsxReader.openBytes', ...diagnosticAt('diagnostics', 0)),
  ...(['Verifier.verifyBytes', 'Viewer.treeBytes'] as const).flatMap((entry) =>
    keys(entry, [['ok'], ['boolean']], ...ERROR, ...diagnosticAt('diagnostics', 0)),
  ),
  ...keys(
    'Viewer.treeBytes',
    [['complete'], ['boolean']],
    [['relationshipsKnown'], ['boolean']],
    ...relationshipAt('relationships', 0),
    [[...PART, 'name'], ['string']],
    [
      [...PART, 'contentType'],
      ['string', 'null'],
    ],
    [[...PART, 'contentTypeKnown'], ['boolean']],
    [[...PART, 'size'], ['number']],
    [[...PART, 'compressedSize'], ['number']],
    [[...PART, 'readable'], ['boolean']],
    [
      [...PART, 'referenced'],
      ['boolean', 'null'],
    ],
    [[...PART, 'relationshipsKnown'], ['boolean']],
    ...relationshipAt(...PART, 'relationships', 0),
  ),
  ...keys(
    'Viewer.describeSheetBytes',
    [['ok'], ['boolean']],
    [['sheet', 'index'], ['number']],
    [['sheet', 'name'], ['string']],
    [['sheet', 'kind'], ['string']],
    [['sheet', 'state'], ['string']],
    [['dimension'], ['string', 'null']],
    [['used'], ['string', 'null']],
    [['shown'], ['string', 'null']],
    [['truncated', 'rows'], ['boolean']],
    [['truncated', 'columns'], ['boolean']],
    [['truncated', 'merges'], ['boolean']],
    [['complete'], ['boolean']],
    [['rows', 0, 'row'], ['number']],
    [[...CELL, 'ref'], ['string']],
    [[...CELL, 'type'], ['string']],
    [
      [...CELL, 'value'],
      ['string', 'number', 'boolean'],
    ],
    [
      [...CELL, 'truncated'],
      ['boolean', 'absent'],
    ],
  ),
  ...keys(
    'Writer.openBytes',
    [['ok'], ['boolean']],
    [[...SHEET, 'name'], ['string']],
    [[...SHEET, 'added'], ['boolean']],
    [
      [...SHEET, 'firstRow'],
      ['number', 'null'],
    ],
    [
      [...SHEET, 'lastRow'],
      ['number', 'null'],
    ],
    [
      [...SHEET, 'rowsOp'],
      ['string', 'null'],
    ],
    [['stylesPart', 'cellFormats'], ['number']],
    [['stylesPart', 'cellFormatsAdded'], ['number']],
    ...diagnosticAt('carriedDiagnostics', 0),
    [
      ['diagnostics', 0, 'location', 'line'],
      ['number', 'absent'],
    ],
  ),
];

/** The value `path` leads to in a result; undefined when the result has none there. */
function valueAt(result: Result<unknown>, path: Path): unknown {
  // The value of a `Tree`, a `Grid` or a `WriteOutput` has the keys of the JSON.
  const from = path[0] === 'error' || path[0] === 'diagnostics' ? result : result.value;
  return path.reduce<unknown>((at, key) => (at as Json | null)?.[key], from);
}

/** A result that could not be read, for the reason `why`. */
function unreadable(result: Result<unknown>, why: string): void {
  const { success, value, diagnostics, error } = result;
  expect([success, value, diagnostics, error?.code]).toEqual([
    false,
    null,
    [],
    'diagnostics_unreadable',
  ]);
  expect(error?.message).toMatch(/^the engine's (result|diagnostics) could not be read: /);
  expect(error?.message.replace(/^.*? could not be read: /, '')).toBe(why);
}

describe('a value of the engine JSON', () => {
  it.each(Object.keys(ENTRIES) as Entry[])('is read by %s when each is of its type', (entry) => {
    const { error, diagnostics } = read(entry, WHOLE[entry]);
    expect([error?.code, diagnostics.length]).toEqual(['io', 1]);
  });

  it.each(KEYS)('of %s is taken at %j only when it is %j', (entry, path, kinds) => {
    const key = path.at(-1) as string;
    const needed = NOT[kinds.filter((kind) => kind !== 'null' && kind !== 'absent').join(' ')];
    for (const [kind, values] of Object.entries(VALUES)) {
      for (const value of values) {
        const result = read(entry, having(WHOLE[entry], path, value));
        if (kinds.includes(kind as Kind)) {
          expect(result.error?.code).not.toBe('diagnostics_unreadable');
          if (!CHANGED.has(key)) {
            // Only `truncated` of a cell may be left out: it is false then.
            expect(valueAt(result, path)).toBe(kind === 'absent' ? false : value);
          }
        } else {
          unreadable(result, kind === 'absent' ? `no \`${key}\`` : `\`${key}\` ${needed}`);
        }
      }
    }
  });

  it('is `ok` or `has_errors` when it says that the call failed, and no other value', () => {
    for (const entry of Object.keys(ENTRIES) as Entry[]) {
      const reader = entry === 'XlsxReader.openBytes';
      const key = reader ? 'has_errors' : 'ok';
      const clean = { ...WHOLE[entry], error: null, diagnostics: [] };
      expect(read(entry, { ...clean, [key]: !reader }).success).toBe(true);
      expect(read(entry, { ...clean, [key]: reader }).success).toBe(false);
      for (const value of ['false', 'true', 0, 1, null]) {
        unreadable(read(entry, { ...clean, [key]: value }), `\`${key}\` is not a boolean`);
      }
    }
  });

  it.each(Object.keys(ENTRIES) as Entry[])(
    'is the `error` of a failed result of %s, also when the JSON says that the call did not fail',
    (entry) => {
      const fine = { ...WHOLE[entry], diagnostics: [], ok: true, has_errors: false };
      const of = (error: unknown) => read(entry, { ...fine, error });
      expect(of(null)).toMatchObject({ success: true, error: null });
      const failed = of({ code: 'io', message: 'm', detail: 'd' });
      expect(failed).toMatchObject({
        success: false,
        error: { code: 'io', message: 'm', detail: 'd' },
      });
      // Only a view and a write session give a value when they fail.
      expect(failed.value).toEqual(entry === 'XlsxReader.openBytes' ? null : of(null).value);
      for (const error of ['io', '', 5, 0, true, false, []]) {
        unreadable(of(error), '`error` is not an object');
      }
      unreadable(of(undefined), 'no `error`');
      unreadable(of({}), 'no `code`');
      unreadable(of({ code: 'io' }), 'no `message`');
      unreadable(of({ code: 'io', message: 'm' }), 'no `detail`');
      unreadable(of({ code: 'io', message: 'm', detail: 5 }), '`detail` is not a string');
      unreadable(of({ code: 5, message: 'm' }), '`code` is not a string');
    },
  );

  it.each<[Entry, Path]>([
    ['Viewer.treeBytes', ['relationships', 0, 'target']],
    ['Viewer.treeBytes', [...PART, 'relationships', 0, 'target']],
  ])('is one of `part` and `external` in the target of a relationship: %s, %j', (entry, path) => {
    const target = (value: unknown) => read(entry, having(WHOLE[entry], path, value));
    const taken = (value: unknown) => valueAt(target(value), path);
    for (const text of ['https://example.com', '']) {
      expect(taken({ external: text })).toEqual({ part: null, external: text });
      expect(taken({ part: text })).toEqual({ part: text, external: null });
    }
    const why = '`target` does not have exactly one of `part` and `external`';
    unreadable(target({}), why);
    unreadable(target({ part: '/a', external: 'b' }), why);
    for (const value of [null, 1, true, {}, []]) {
      unreadable(target({ part: value }), '`part` is not a string');
      unreadable(target({ external: value }), '`external` is not a string');
      unreadable(target({ part: '/a', external: value }), '`external` is not a string');
    }
  });

  it('is a string for each of the `merges`', () => {
    for (const value of [null, 1, true, {}, []]) {
      unreadable(
        read('Viewer.describeSheetBytes', { ...GRID, merges: ['A1:B1', value] }),
        '`merges` has an element that is not a string',
      );
    }
    for (const merges of [[], ['']]) {
      expect(read('Viewer.describeSheetBytes', { ...GRID, merges }).value).toMatchObject({
        merges,
      });
    }
  });

  it('is an object, or null, for the `sheet` of a grid and the `stylesPart` of a write', () => {
    for (const [entry, key] of [
      ['Viewer.describeSheetBytes', 'sheet'],
      ['Writer.openBytes', 'stylesPart'],
    ] as const) {
      expect(read(entry, { ...WHOLE[entry], [key]: null }).value).toMatchObject({ [key]: null });
      for (const value of [1, 'a', false, []]) {
        unreadable(read(entry, { ...WHOLE[entry], [key]: value }), `\`${key}\` is not an object`);
      }
      unreadable(read(entry, { ...WHOLE[entry], [key]: undefined }), `no \`${key}\``);
    }
  });

  it.each(Object.keys(ENTRIES) as Entry[])(
    'is an object, or null, for the error and the fields of a diagnostic of %s',
    (entry) => {
      const of = (path: Path, value: unknown) => read(entry, having(WHOLE[entry], path, value));
      expect(of(['error'], null).error).toBeNull();
      unreadable(of(['error'], 'io'), '`error` is not an object');
      unreadable(of(['diagnostics', 0, 'args'], null), '`args` is null, not a plain object');
      for (const key of ['decidedBy', 'fix']) {
        expect(of(['diagnostics', 0, key], { a: 1 }).diagnostics[0]).toMatchObject({
          [key]: { a: 1 },
        });
        unreadable(of(['diagnostics', 0, key], 1), `\`${key}\` is a number, not a plain object`);
      }
    },
  );

  it('may be a kind, a state, a type, a severity or an op the package does not know', () => {
    const grid = having(having(GRID, ['sheet', 'kind'], 'new'), ['sheet', 'state'], 'new');
    expect(
      read('Viewer.describeSheetBytes', having(grid, [...CELL, 'type'], 'new')).value,
    ).toMatchObject({
      sheet: { kind: 'unknown', state: 'unknown' },
      rows: [{ cells: [{ type: 'new' }] }],
    });
    const output = having(OUTPUT, [...SHEET, 'rowsOp'], 'new');
    const written = read('Writer.openBytes', having(output, ['diagnostics', 0, 'severity'], 'new'));
    expect(written.value).toMatchObject({ sheets: [{ rowsOp: 'new' }], stop: null });
    expect(written.diagnostics[0]?.severity).toBe('new');
  });

  it('is ignored for a key the package does not know', () => {
    for (const entry of Object.keys(ENTRIES) as Entry[]) {
      const known = read(entry, WHOLE[entry]);
      expect(read(entry, { ...WHOLE[entry], added: [1] })).toEqual(known);
    }
  });

  it('gives the call the line of a diagnostic names, and no element for a `pointer` of no row', () => {
    const at = (location: Json) =>
      read('Writer.openBytes', having(OUTPUT, ['diagnostics', 0, 'location'], location)).value;
    expect(at({ line: 2 })).toMatchObject({ stop: { call: 0, item: null } });
    expect(at({ line: 2, pointer: 3 })).toMatchObject({ stop: { call: 0, item: null } });
    expect(at({ pointer: '/rows/1' })).toMatchObject({ stop: null });
  });
});
