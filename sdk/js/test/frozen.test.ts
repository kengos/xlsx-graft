// Every object and array made from the JSON of the engine is frozen. The JSON
// here is made up, with one of each thing it can hold.

import { expect, it } from 'vitest';
import type { Result } from '../src/index.js';
import * as verifyReport from '../src/verifyReport.js';
import * as viewContent from '../src/viewContent.js';
import * as viewReport from '../src/viewReport.js';
import * as writeReport from '../src/writeReport.js';

const RECORD = {
  code: 'c',
  severity: 'error',
  message: 'm',
  args: { a: [{ b: 1 }] },
  location: { line: 4, a: {} },
  decidedBy: { a: {} },
  fix: { a: [[]] },
};
const FAILED = {
  ok: false,
  error: { code: 'c', message: 'm', detail: null },
  diagnostics: [RECORD],
};
const RELATIONSHIPS = [{ id: 'r', type: 't', target: { part: '/a' } }];
const TREE = {
  ...FAILED,
  complete: true,
  relationshipsKnown: true,
  relationships: RELATIONSHIPS,
  parts: [
    {
      name: '/a',
      contentType: 't',
      contentTypeKnown: true,
      size: 1,
      compressedSize: 1,
      readable: true,
      referenced: true,
      relationshipsKnown: true,
      relationships: RELATIONSHIPS,
    },
  ],
};
const GRID = {
  ...FAILED,
  sheet: { index: 0, name: 'S', kind: 'worksheet', state: 'visible' },
  dimension: 'A1',
  used: 'A1',
  shown: 'A1',
  truncated: { rows: false, columns: false, merges: false },
  complete: true,
  rows: [{ row: 1, cells: [{ ref: 'A1', type: 'number', value: 1 }] }],
  merges: ['A1:B2'],
};
const WRITTEN = {
  ...FAILED,
  sheets: [{ name: 'S', added: true, firstRow: 1, lastRow: 1, rowsOp: null }],
  stylesPart: { cellFormats: 1, cellFormatsAdded: 1 },
  carriedDiagnostics: [RECORD],
};

/** The path of each object and array in `value`, itself included, and whether it is frozen. */
function objects(value: unknown, path = ''): [string, boolean][] {
  if (typeof value !== 'object' || value === null) {
    return [];
  }
  const inside = Object.entries(value).flatMap(([key, member]) =>
    objects(member, `${path}/${key}`),
  );
  return [[path, Object.isFrozen(value)], ...inside];
}

const outcome = (json: object) => ({ status: 0, value: JSON.stringify(json) });

const DIAGNOSTIC = [
  '',
  '/args',
  '/args/a',
  '/args/a/0',
  '/location',
  '/location/a',
  '/decidedBy',
  '/decidedBy/a',
  '/fix',
  '/fix/a',
  '/fix/a/0',
];
const RELATIONSHIP = ['', '/0', '/0/target'];
const under = (path: string, paths: string[]) => paths.map((inside) => `${path}${inside}`);

it.each<[string, () => Result<unknown>, string[]]>([
  ['a verification', () => verifyReport.call(outcome(FAILED)), []],
  [
    'a tree',
    () => viewReport.call(outcome(TREE), viewContent.tree),
    [
      '/value',
      ...under('/value/relationships', RELATIONSHIP),
      '/value/parts',
      '/value/parts/0',
      ...under('/value/parts/0/relationships', RELATIONSHIP),
    ],
  ],
  [
    'a grid',
    () => viewReport.call(outcome(GRID), viewContent.grid),
    [
      '/value',
      '/value/sheet',
      '/value/truncated',
      '/value/rows',
      '/value/rows/0',
      '/value/rows/0/cells',
      '/value/rows/0/cells/0',
      '/value/merges',
    ],
  ],
  [
    'a write session',
    () =>
      writeReport.call({
        status: 0,
        result: JSON.stringify(WRITTEN),
        callAt: () => 0,
        firstItemAt: () => null,
      }),
    [
      '/value',
      '/value/sheets',
      '/value/sheets/0',
      '/value/stylesPart',
      '/value/carriedDiagnostics',
      ...under('/value/carriedDiagnostics/0', DIAGNOSTIC),
      '/value/stop',
    ],
  ],
])('every object and array of the result of %s is frozen', (_, call, value) => {
  const paths = [
    '',
    ...value,
    '/error',
    '/error/args',
    '/error/location',
    '/diagnostics',
    ...under('/diagnostics/0', DIAGNOSTIC),
  ];

  expect(objects(call())).toEqual(paths.map((path) => [path, true]));
});
