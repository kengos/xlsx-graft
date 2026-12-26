/**
 * Which objects the package takes as a plain object, at each place a caller
 * gives one: the policy, the options, the request, a row and a cell.
 */

import { parse } from 'node:querystring';
import { runInNewContext } from 'node:vm';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  Cell,
  type CellValue,
  Diagnostic,
  PolicyInvalidError,
  type SheetRequest,
  Verifier,
  type VerifyRules,
  Viewer,
  type WriteRow,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { fixture } from './support/engine.js';
import {
  bundled,
  dictionary,
  extendingNull,
  inheriting,
  moduleNamespace,
  rawJson,
  withHidden,
} from './support/objects.js';
import { lines, output } from './support/session.js';
import { thrown } from './support/thrown.js';
import { type Spy, spyOnWrite } from './support/writeSpy.js';

const TABLE = fixture('table.xlsx');
const writer = new Writer();
const viewer = new Viewer();
let spy: Spy;

beforeEach(() => {
  spy = spyOnWrite();
});

afterEach(() => {
  spy.restore();
});

/** The op lines a session sends for `build`, on a workbook with the sheet `S`. */
function sent(build: (book: WriteSession) => void): string {
  writer.create(output(), (book) => {
    book.addSheet('S');
    build(book);
  });
  return spy.sent();
}

const written = (...ops: string[]) => lines('create', '{"op":"addSheet","name":"S"}', ...ops);

/** What `call` throws inside a session. */
function thrownIn(call: (book: WriteSession) => void): [string, string] {
  let found: [string, string] | undefined;
  writer.create(output(), (book) => {
    found = thrown(() => call(book));
  });
  return found as [string, string];
}

/** Whether a policy of `maxEntries: 1` reached the engine: no workbook has one entry. */
function limits(policy: object): boolean {
  const result = new Verifier({ policy: policy as Record<string, unknown> }).verify(TABLE);
  return result.diagnostics.some((d) => d.decidedBy?.source === 'policy');
}

describe('a plain object', () => {
  // Each entry makes an object that holds the keys and values it is given.
  const MADE: [string, (values: object) => object][] = [
    ['an object literal', (values) => ({ ...values })],
    ['a frozen object', (values) => Object.freeze({ ...values })],
    ['an object with no prototype', (values) => Object.assign(Object.create(null), values)],
    [
      'a frozen object with no prototype',
      (values) => Object.freeze(Object.assign(Object.create(null), values)),
    ],
    ['what JSON.parse returns', (values) => JSON.parse(JSON.stringify(values))],
    ['an object of another realm', (v) => Object.assign(runInNewContext('({})'), v)],
    [
      'an object of another realm with no prototype',
      (values) => Object.assign(runInNewContext('Object.create(null)'), values),
    ],
    [
      'what JSON.parse of another realm returns',
      (values) => runInNewContext('JSON.parse(text)', { text: JSON.stringify(values) }),
    ],
    ['the module object of a bundler', (values) => bundled({ ...values })],
    ['the module object of a bundler with __esModule', (values) => bundled({ ...values }, true)],
    ['an object made by a constructor with an empty prototype', dictionary],
    ['an instance of a class that extends null', extendingNull],
    ['an object with a hidden key', (values) => withHidden({ ...values }, '__ob__', () => 1)],
    [
      'an object with a hidden symbol key',
      (values) => Object.defineProperty({ ...values }, Symbol('x'), { value: 1 }),
    ],
    [
      'an object that inherits a hidden key',
      (values) => inheriting(withHidden({}, 'hidden', 1), values),
    ],
    ['a Proxy of an object literal', (values) => new Proxy({ ...values }, {})],
  ];

  it.each(MADE)('may be the policy: %s', (_, make) => {
    expect(limits(make({ maxEntries: 1 }))).toBe(true);
    expect(limits(make({ maxEntries: 1000 }))).toBe(false);
  });

  it.each(MADE)('may be the options and the request: %s', (_, make) => {
    const strict = new Verifier(make({ policy: { maxEntries: 1 } }));
    expect(strict.verify(TABLE).success).toBe(false);
    const grid = viewer.describeSheet(TABLE, make({ maxRows: 1 })).value;
    expect(grid?.rows.map((row) => row.row)).toEqual([1]);
  });

  it.each(MADE)('may be a row, a cell and a value of an op: %s', (_, make) => {
    const found = sent((book) => {
      book.rows('S', [make({ height: 20, cells: [make({ number: 1 })] }) as WriteRow]);
      book.cell('S', 'A2', make({ number: 2 }) as CellValue);
      book.cell('S', 'A3', Cell.duration(make({ milliseconds: 1000 }) as never));
      book.rawOp(make({ op: 'freezePanes', sheet: 'S', rows: 1 }) as never);
      book.style('Bold', { font: make({ bold: true }) });
    });
    expect(found).toBe(
      written(
        '{"op":"rows","sheet":"S","rows":[{"height":20,"cells":[{"number":1}]}]}',
        '{"op":"cell","sheet":"S","at":"A2","number":2}',
        '{"op":"cell","sheet":"S","at":"A3","duration":"0:00:01.000"}',
        '{"op":"freezePanes","sheet":"S","rows":1}',
        '{"op":"style","name":"Bold","font":{"bold":true}}',
      ),
    );
  });

  it('may have no prototype and `rawJSON` as its one key, frozen or not', () => {
    const open = Object.assign(Object.create(null), { rawJSON: '1' });
    const frozen = Object.freeze(Object.assign(Object.create(null), { rawJSON: '1' }));
    const found = sent((book) => {
      book.cell('S', 'A1', open as CellValue);
      book.cell('S', 'A2', frozen as CellValue);
    });
    expect(found).toBe(
      written(
        '{"op":"cell","sheet":"S","at":"A1","rawJSON":"1"}',
        '{"op":"cell","sheet":"S","at":"A2","rawJSON":"1"}',
      ),
    );
  });

  it('may be the namespace of a module', async () => {
    expect(limits(await moduleNamespace(1))).toBe(true);
    expect(limits(await moduleNamespace(1000))).toBe(false);
  });

  it('may have a key `__proto__`, which is written as any other', () => {
    const policy = JSON.parse('{"__proto__":{"a":1},"maxEntries":1000}');
    expect(() => new Verifier({ policy })).toThrow(PolicyInvalidError);
    expect(sent((book) => book.cell('S', 'A1', JSON.parse('{"__proto__":{"a":1}}')))).toBe(
      written('{"op":"cell","sheet":"S","at":"A1","__proto__":{"a":1}}'),
    );
  });

  it('may be a parsed query', () => {
    const { value } = viewer.describeSheet(TABLE, parse('range=B2:B2') as SheetRequest);
    expect(value?.rows.flatMap((row) => row.cells).map((cell) => cell.ref)).toEqual(['B2']);
    expect(sent((book) => book.cell('S', 'A1', parse('string=a') as CellValue))).toBe(
      written('{"op":"cell","sheet":"S","at":"A1","string":"a"}'),
    );
  });

  it('may be Math, which shows no key: it is as `{}`', () => {
    expect(new Verifier({ policy: Math as never }).verify(TABLE).success).toBe(true);
    expect(sent((book) => book.rows('S', [[Math as never]]))).toBe(
      written('{"op":"rows","sheet":"S","rows":[{"cells":[{}]}]}'),
    );
  });

  it('is written without the hidden keys it inherits', () => {
    const cell = inheriting(withHidden({}, 'style', 'Bold'), { number: 1 });
    expect(sent((book) => book.rows('S', [[cell as CellValue]]))).toBe(
      written('{"op":"rows","sheet":"S","rows":[{"cells":[{"number":1}]}]}'),
    );
  });

  it('may be a policy while Object.prototype has an enumerable key', () => {
    const prototype = Object.prototype as unknown as Record<string, unknown>;
    // The options have no prototype, as the key added is no option.
    const options = Object.assign(Object.create(null), { policy: { maxEntries: 1 } });
    prototype.added = 1;
    let verifier: Verifier;
    try {
      expect(thrown(() => new Verifier({ policy: null }))).toEqual([
        'TypeError',
        '`options` has no key `added`',
      ]);
      verifier = new Verifier(options);
    } finally {
      delete prototype.added;
    }
    expect(verifier.verify(TABLE).success).toBe(false);
  });
});

describe('an array given as a row', () => {
  it('is read by its indexes alone', () => {
    const match = 'a1'.match(/(?<letter>[a-z])(\d)/) as unknown as WriteRow;
    const row = Object.assign([1], { height: 30, [Symbol('x')]: 1 });
    expect(sent((book) => book.rows('S', [match, row]))).toBe(
      written('{"op":"rows","sheet":"S","rows":[{"cells":["a1","a","1"]},{"cells":[1]}]}'),
    );
  });
});

// The keys each place takes, so that only where the keys are held is wrong.
const PLACES: [string, object, (given: never) => [string, string], (kind: string) => string][] = [
  [
    'the options',
    { policy: null },
    (options) => thrown(() => new Verifier(options)),
    (kind) => `\`options\` is ${kind}, not a plain object`,
  ],
  [
    'the options of an op method',
    { position: 0 },
    (options) => thrownIn((book) => book.addSheet('T', options)),
    (kind) => `\`options\` is ${kind}, not a plain object`,
  ],
  [
    'the policy',
    { maxEntries: 1 },
    (policy) => thrown(() => new Verifier({ policy })),
    (kind) => `\`policy\` is ${kind}, not a plain object`,
  ],
  [
    'an object inside the policy',
    { parts: [] },
    (x) => thrown(() => new Verifier({ policy: { x } })),
    (kind) => `the value at "/policy/x" is ${kind}, which is no JSON value`,
  ],
  [
    'the rules',
    { failOn: 'warn' },
    (rules) => thrown(() => new Verifier().verify(TABLE, rules as VerifyRules)),
    (kind) => `\`rules\` is ${kind}, not a plain object`,
  ],
  [
    'the request',
    { maxRows: 1 },
    (request) => thrown(() => viewer.describeSheet(TABLE, request)),
    (kind) => `\`request\` is ${kind}, not a plain object`,
  ],
  [
    'a row',
    { cells: [] },
    (row) => thrownIn((book) => book.rows('S', [row])),
    (kind) =>
      `the value at "/rows/0" is ${kind}, which is no row: a row is an array of cells, or an ` +
      'object with cells, row and height',
  ],
  [
    'a cell of a row',
    { string: 'a' },
    (cell) => thrownIn((book) => book.rows('S', [[1, cell]])),
    (kind) =>
      `the value at "/rows/0/cells/1" is ${kind}, which is no cell value: a cell takes null, a ` +
      'string, a boolean, a number, a Date, a CalendarDate, a TimeOfDay, a CellError or a ' +
      'tagged cell',
  ],
  [
    'the value of `cell`',
    { string: 'a' },
    (cell) => thrownIn((book) => book.cell('S', 'A1', cell)),
    (kind) =>
      `the value at "/value" is ${kind}, which is no cell value: a cell takes null, a string, ` +
      'a boolean, a number, a Date, a CalendarDate, a TimeOfDay, a CellError or a tagged cell',
  ],
  [
    'an op',
    { op: 'x' },
    (op) => thrownIn((book) => book.rawOp(op)),
    (kind) => `the value at "" is ${kind}, which is no JSON value`,
  ],
  [
    'the object of Cell.duration',
    { milliseconds: 1 },
    (value) => thrown(() => Cell.duration(value)),
    (kind) =>
      `Cell.duration takes no ${kind.replace(/^an? /, '')}; give a text such as '36:15:00', or ` +
      '{ milliseconds: v }',
  ],
];

describe('an object that is not plain', () => {
  it.each(PLACES)('is refused as %s when it inherits a key', (_, holds, call, message) => {
    const expected = ['TypeError', message('an object that inherits keys')];
    const foreign = runInNewContext('Object.create(Object.assign(Object.create(null), holds))', {
      holds,
    });
    expect(call(inheriting(holds) as never)).toEqual(expected);
    expect(call(inheriting(holds, holds) as never)).toEqual(expected);
    expect(call(inheriting({ [Symbol('x')]: 1 }, holds) as never)).toEqual(expected);
    expect(call(foreign as never)).toEqual(expected);
  });

  it.each(PLACES)(
    'is refused as %s when it is an instance of a class or inherits from an object literal',
    (_, holds, call, message) => {
      class Money {}
      expect(call(Object.create(holds) as never)).toEqual([
        'TypeError',
        message('an Object instance'),
      ]);
      expect(call(new Map() as never)).toEqual(['TypeError', message('a Map instance')]);
      expect(call(Object.assign(new Money(), holds) as never)).toEqual([
        'TypeError',
        message('a Money instance'),
      ]);
    },
  );

  it('may not be an object that inherits an enumerable `constructor` alone', () => {
    const made = () => inheriting({ constructor: 1 }, { maxEntries: 1 }) as never;
    expect(thrown(() => new Verifier({ policy: made() }))).toEqual([
      'TypeError',
      '`policy` is an object that inherits keys, not a plain object',
    ]);
    expect(thrownIn((book) => book.rawOp({ op: 'x', at: made() }))).toEqual([
      'TypeError',
      'the value at "/at" is an object that inherits keys, which is no JSON value',
    ]);
  });

  it('may not be an object of another realm whose Object.prototype has an enumerable key', () => {
    const policy = runInNewContext('Object.prototype.a = 1; ({})');
    expect(thrown(() => new Verifier({ policy }))).toEqual([
      'TypeError',
      '`policy` is an object that inherits keys, not a plain object',
    ]);
  });

  it('is refused at a place that takes named keys by the key it inherits, when that is not one', () => {
    expect(thrown(() => new Verifier(inheriting({ polcy: 1 })))).toEqual([
      'TypeError',
      '`options` has no key `polcy`',
    ]);
  });
});

describe('a JSON.rawJSON value', () => {
  // `rawJSON`, the one key it holds, is not one the options, the rules or the request take.
  const NAMED = ['the options', 'the options of an op method', 'the rules', 'the request'];

  it.each(PLACES.filter(([place]) => !NAMED.includes(place)))(
    'is refused as %s',
    (_, __, call, message) => {
      const expected = ['TypeError', message('a JSON.rawJSON value')];
      expect(call(rawJson('1') as never)).toEqual(expected);
      expect(call(runInNewContext("JSON.rawJSON('1')") as never)).toEqual(expected);
    },
  );

  it.each<[string, () => [string, string], string]>([
    [
      'the options',
      () => thrown(() => new Verifier(rawJson('1'))),
      '`options` has no key `rawJSON`',
    ],
    [
      'the rules',
      () => thrown(() => new Verifier().verify(TABLE, rawJson('1'))),
      '`rules` has no key `rawJSON`',
    ],
    [
      'a rule',
      () => thrown(() => new Verifier().verify(TABLE, { failOn: rawJson('"warn"') as never })),
      'the value at "/rules/failOn" is a JSON.rawJSON value, which is no JSON value',
    ],
    [
      'the request',
      () => thrown(() => viewer.describeSheet(TABLE, rawJson('1'))),
      '`request` has no key `rawJSON`',
    ],
    [
      'the value of a tagged cell',
      () => thrownIn((book) => book.rows('S', [[{ number: rawJson('1.50') as never }]])),
      'the value at "/rows/0/cells/0/number" is a JSON.rawJSON value, which is no JSON value',
    ],
    [
      'the value given to a function of Cell',
      () => thrown(() => Cell.number(rawJson('1') as never)),
      'the value at "/number" is a JSON.rawJSON value; the functions of `Cell` take null, a ' +
        'string, a number or a boolean',
    ],
    [
      'the height of a row',
      () => thrownIn((book) => book.rows('S', [{ height: rawJson('20') as never, cells: [] }])),
      'the value at "/rows/0/height" is a JSON.rawJSON value, which is no JSON value',
    ],
    [
      'a value of rawOp',
      () => thrownIn((book) => book.rawOp({ op: 'x', at: [rawJson('1')] })),
      'the value at "/at/0" is a JSON.rawJSON value, which is no JSON value',
    ],
    [
      'a value of an op method',
      () => thrownIn((book) => book.columnWidth('S', 'A', rawJson('1') as never)),
      'the value at "/width" is a JSON.rawJSON value, which is no JSON value',
    ],
    [
      '`default`',
      () =>
        thrown(() =>
          writer.create(output(), { default: { rowHeight: rawJson('20') as never } }, () => {}),
        ),
      'the value at "/default/rowHeight" is a JSON.rawJSON value, which is no JSON value',
    ],
    [
      'a field of a Diagnostic',
      () => thrown(() => new Diagnostic({ code: rawJson('"io"') } as never)),
      '`code` is a JSON.rawJSON value, not a string',
    ],
  ])('is refused as %s', (_, call, message) => {
    expect(call()).toEqual(['TypeError', message]);
  });
});
