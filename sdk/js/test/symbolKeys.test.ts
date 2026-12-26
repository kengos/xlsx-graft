/** An enumerable symbol key of an object, at each place a caller gives an object. */

import { describe, expect, it } from 'vitest';
import {
  Cell,
  type CellValue,
  Diagnostic,
  Verifier,
  Viewer,
  version,
  type WriteRow,
  Writer,
  type WriteSession,
} from '../src/index.js';
import { fixture } from './support/engine.js';
import { inheriting } from './support/objects.js';
import { lines, output } from './support/session.js';
import { thrown } from './support/thrown.js';
import { spyOnWrite } from './support/writeSpy.js';

const TABLE = fixture('table.xlsx');
const writer = new Writer();

/** What `call` throws inside a session. */
function thrownIn(call: (book: WriteSession) => void): [string, string] {
  let found: [string, string] | undefined;
  writer.create(output(), (book) => {
    found = thrown(() => call(book));
  });
  return found as [string, string];
}

// Each entry: the place, a call that gives the object there with the keys of
// `held` too, and what the message names.
type Entry = [string, (held: Record<symbol, unknown>) => [string, string], string];

const NAMED: Entry[] = [
  ['the options of new Verifier', (x) => thrown(() => new Verifier(x)), '`options`'],
  ['the options of version', (x) => thrown(() => version(x)), '`options`'],
  [
    'the options of a call of a Writer',
    (x) => thrown(() => writer.create(output(), x, () => {})),
    '`options`',
  ],
  [
    'the options of an op method',
    (x) => thrownIn((book) => book.addSheet('S', { position: 0, ...x })),
    '`options`',
  ],
  [
    'the format of a style',
    (x) => thrownIn((book) => book.style('Bold', { font: { bold: true }, ...x })),
    '`options`',
  ],
  [
    'the options of a function of Cell',
    (x) => thrown(() => Cell.string('a', { style: 'Bold', ...x })),
    '`options`',
  ],
  [
    'the rules',
    (x) => thrown(() => new Verifier().verify(TABLE, { failOn: 'warn', ...x })),
    '`rules`',
  ],
  [
    'the request',
    (x) => thrown(() => new Viewer().describeSheet(TABLE, { maxRows: 1, ...x })),
    '`request`',
  ],
  [
    'the fields of a Diagnostic',
    (x) => thrown(() => new Diagnostic({ code: 'io', severity: 'error', message: 'm', ...x })),
    '`fields`',
  ],
];

const WHOLE: Entry[] = [
  ['the policy', (x) => thrown(() => new Verifier({ policy: { maxEntries: 1, ...x } })), '/policy'],
  [
    'an object inside the policy',
    (x) => thrown(() => new Verifier({ policy: { parts: [{ ...x }] } })),
    '/policy/parts/0',
  ],
  [
    'an object inside a rule',
    (x) => thrown(() => new Verifier().verify(TABLE, { targets: [{ ...x }] as never })),
    '/rules/targets/0',
  ],
  [
    '`default`',
    (x) => thrown(() => writer.create(output(), { default: { rowHeight: 20, ...x } }, () => {})),
    '/default',
  ],
  ['an op', (x) => thrownIn((book) => book.rawOp({ op: 'x', ...x })), ''],
  ['an object inside an op', (x) => thrownIn((book) => book.rawOp({ op: 'x', a: x })), '/a'],
  [
    'a group of the format of a style',
    (x) => thrownIn((book) => book.style('Bold', { font: { bold: true, ...x } })),
    '/font',
  ],
  [
    'the declaration of a column',
    (x) => thrownIn((book) => book.rows('S', [], { columns: [{ type: 'string', ...x }] })),
    '/columns/0',
  ],
  [
    'a row',
    (x) => thrownIn((book) => book.rows('S', [{ cells: [], ...x } as WriteRow])),
    '/rows/0',
  ],
  [
    'a cell of a row',
    (x) => thrownIn((book) => book.rows('S', [[1, { string: 'a', ...x } as CellValue]])),
    '/rows/0/cells/1',
  ],
  [
    'the value of `cell`',
    (x) => thrownIn((book) => book.cell('S', 'A1', { string: 'a', ...x } as CellValue)),
    '/value',
  ],
];

describe('an enumerable symbol key', () => {
  it.each(NAMED)('is refused in %s', (_, call, what) => {
    expect(call({ [Symbol('x')]: 1 })).toEqual(['TypeError', `${what} has no key Symbol(x)`]);
    expect(call({ [Symbol()]: undefined })).toEqual(['TypeError', `${what} has no key Symbol()`]);
  });

  it.each(WHOLE)('is refused in %s', (_, call, pointer) => {
    const message = `the value at "${pointer}" has the symbol key`;
    expect(call({ [Symbol('x')]: 1 })).toEqual(['TypeError', `${message} Symbol(x)`]);
    expect(call({ [Symbol()]: undefined })).toEqual(['TypeError', `${message} Symbol()`]);
  });

  it('is refused in the object of Cell.duration', () => {
    expect(thrown(() => Cell.duration({ milliseconds: 1, [Symbol('x')]: 1 } as never))).toEqual([
      'TypeError',
      'the keys of the object given to Cell.duration are not `milliseconds` alone; give a text ' +
        "such as '36:15:00', or { milliseconds: v }",
    ]);
  });

  it('is not named for an object that is not plain', () => {
    class Money {}
    const value = Object.assign(new Money(), { [Symbol('x')]: 1 });
    expect(thrown(() => new Verifier({ policy: { a: value } }))).toEqual([
      'TypeError',
      'the value at "/policy/a" is a Money instance, which is no JSON value',
    ]);
  });

  it('is named for an instance of a class given as the fields of a Diagnostic', () => {
    const own: unique symbol = Symbol('x');
    class Fields {
      code = 'io';
      severity = 'error';
      message = 'm';
      [own] = 1;
    }
    expect(thrown(() => new Diagnostic(new Fields()))).toEqual([
      'TypeError',
      '`fields` has no key Symbol(x)',
    ]);
  });

  it('is named without its value being read', () => {
    const held = () =>
      Object.defineProperty({}, Symbol('x'), {
        enumerable: true,
        get: () => {
          throw new Error('read');
        },
      });
    expect(thrown(() => new Verifier(held()))).toEqual([
      'TypeError',
      '`options` has no key Symbol(x)',
    ]);
    expect(thrown(() => new Verifier({ policy: { a: held() } }))).toEqual([
      'TypeError',
      'the value at "/policy/a" has the symbol key Symbol(x)',
    ]);
    expect(thrown(() => new Verifier({ policy: inheriting(held()) as never }))).toEqual([
      'TypeError',
      '`policy` is an object that inherits keys, not a plain object',
    ]);
    const cell = Object.assign(held(), { string: 'a' }) as CellValue;
    expect(thrownIn((book) => book.cell('S', 'A1', cell))).toEqual([
      'TypeError',
      'the value at "/value" has the symbol key Symbol(x)',
    ]);
    const row = Object.assign(held(), { cells: [] }) as WriteRow;
    expect(thrownIn((book) => book.rows('S', [row]))).toEqual([
      'TypeError',
      'the value at "/rows/0" has the symbol key Symbol(x)',
    ]);
    const duration = Object.assign(held(), { milliseconds: 1 });
    expect(thrown(() => Cell.duration(duration as never))[0]).toBe('TypeError');
  });

  it('is not looked at in an array, which is read by its indexes alone', () => {
    const named = <T>(items: T[]) => Object.assign(items, { x: 1, [Symbol('x')]: 1 });
    const rules = { allowFunctions: named(['SUM']) };
    expect(new Verifier().verify(TABLE, rules).error).toBeNull();
    const spy = spyOnWrite();
    try {
      writer.create(output(), (book) => {
        book.addSheet('S');
        book.rawOp({ op: 'rows', sheet: 'S', rows: named([named([1])]) });
      });
      expect(spy.sent()).toBe(
        lines('create', '{"op":"addSheet","name":"S"}', '{"op":"rows","sheet":"S","rows":[[1]]}'),
      );
    } finally {
      spy.restore();
    }
  });

  it('is named after a string key that is not an option', () => {
    expect(thrown(() => new Verifier({ [Symbol('x')]: 1, polcy: 1 } as never))).toEqual([
      'TypeError',
      '`options` has no key `polcy`',
    ]);
  });

  it('is named in a row and in a cell before what else is wrong with them', () => {
    const symbol = { [Symbol('x')]: 1 };
    const cell = { date: new Date(0), ...symbol } as never;
    const row = { cells: 'a', ...symbol } as never;
    const message = (pointer: string) => [
      'TypeError',
      `the value at "${pointer}" has the symbol key Symbol(x)`,
    ];
    expect(thrownIn((book) => book.rows('S', [[cell]]))).toEqual(message('/rows/0/cells/0'));
    expect(thrownIn((book) => book.cell('S', 'A1', cell))).toEqual(message('/value'));
    expect(thrownIn((book) => book.rows('S', [row]))).toEqual(message('/rows/0'));
  });
});
