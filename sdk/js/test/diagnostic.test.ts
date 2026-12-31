import { describe, expect, it } from 'vitest';
import { Diagnostic } from '../src/index.js';
import {
  bundled,
  dictionary,
  inheriting,
  rawJson,
  withHidden,
  withReadOnlyPrototype,
} from './support/objects.js';
import { thrown } from './support/thrown.js';

const REQUIRED = { code: 'io', severity: 'error', message: 'the disk is full' };

/** `new Diagnostic` of what its type does not let a caller write. */
const make = (given?: unknown) => () => new Diagnostic(given as never);

describe('new Diagnostic', () => {
  it.each<[string, unknown]>([
    ['a value', { ...REQUIRED, decidedby: { rule: 'r' } }],
    ['undefined', { ...REQUIRED, decidedby: undefined }],
    ['inherited', Object.assign(Object.create({ decidedby: { rule: 'r' } }), REQUIRED)],
  ])('refuses a key that a diagnostic does not have: %s', (_, given) => {
    expect(thrown(make(given))).toEqual(['TypeError', '`fields` has no key `decidedby`']);
  });

  it('refuses a key before it reads a field', () => {
    const given = {
      ...REQUIRED,
      get code(): string {
        throw new Error('code was read');
      },
      decidedby: null,
    };

    expect(thrown(make(given))).toEqual(['TypeError', '`fields` has no key `decidedby`']);
  });

  it('refuses a string, whose keys are its indexes', () => {
    expect(thrown(make('abc'))).toEqual(['TypeError', '`fields` has no key `0`']);
  });

  it.each(['code', 'severity', 'message'])('refuses a `%s` that is left out', (key) => {
    const given = Object.fromEntries(Object.entries(REQUIRED).filter(([name]) => name !== key));

    expect(thrown(make(given))).toEqual(['TypeError', `\`${key}\` is undefined, not a string`]);
  });

  it.each<[string, unknown, string]>([
    ['code', 5, 'a number'],
    ['code', ['io'], 'an array'],
    ['severity', true, 'a boolean'],
    ['message', null, 'null'],
  ])('refuses a `%s` that is not a string: %j', (key, value, kind) => {
    const given = { ...REQUIRED, [key]: value };

    expect(thrown(make(given))).toEqual(['TypeError', `\`${key}\` is ${kind}, not a string`]);
  });

  it.each<[string, unknown]>([
    ['an empty array', []],
    ['a number', 5],
    ['a Map', new Map(Object.entries(REQUIRED))],
  ])('refuses %s, which has none of the fields', (_, given) => {
    expect(thrown(make(given))).toEqual(['TypeError', '`code` is undefined, not a string']);
  });

  it('names a key it does not have before a field that is left out', () => {
    expect(thrown(make({ decidedby: null }))).toEqual([
      'TypeError',
      '`fields` has no key `decidedby`',
    ]);
  });

  it('names `severity` before `message` when both are left out', () => {
    expect(thrown(make({ code: 'io' }))).toEqual([
      'TypeError',
      '`severity` is undefined, not a string',
    ]);
  });

  it('takes empty strings', () => {
    const diagnostic = new Diagnostic({ code: '', severity: '', message: '' });

    expect([diagnostic.code, diagnostic.severity, diagnostic.message]).toEqual(['', '', '']);
  });

  it('copies a diagnostic that is given as its fields', () => {
    const original = new Diagnostic({
      ...REQUIRED,
      args: { path: 'out.xlsx' },
      location: { part: 'xl/workbook.xml' },
      decidedBy: { rule: 'r' },
      fix: { hint: 'h' },
    });

    const copy = new Diagnostic(original);

    expect(copy).toStrictEqual(original);
    expect(copy).not.toBe(original);
    expect(Object.isFrozen(copy)).toBe(true);
  });

  it('takes the fields an object inherits', () => {
    expect(new Diagnostic(Object.create(REQUIRED))).toStrictEqual(new Diagnostic(REQUIRED));
  });

  it('freezes a copy of each object it is given, and leaves the object as it was', () => {
    const given = { args: { a: 1 }, location: { b: 2 }, decidedBy: { c: 3 }, fix: { d: 4 } };

    const { args, location, decidedBy, fix } = new Diagnostic({ ...REQUIRED, ...given });

    expect({ args, location, decidedBy, fix }).toStrictEqual(given);
    expect([args, location, decidedBy, fix].map(Object.isFrozen)).toEqual([true, true, true, true]);
    expect(Object.values(given).map(Object.isFrozen)).toEqual([false, false, false, false]);
  });

  it('takes the three required keys alone', () => {
    expect({ ...new Diagnostic(REQUIRED) }).toStrictEqual({
      code: 'io',
      severity: 'error',
      message: 'the disk is full',
      detail: null,
      args: {},
      location: {},
      decidedBy: null,
      fix: null,
    });
  });

  it.each<[string, unknown[], string]>([
    ['null', [null], 'null'],
    ['undefined', [undefined], 'undefined'],
    ['no argument', [], 'undefined'],
  ])('refuses %s', (_, args, kind) => {
    expect(thrown(make(...args))).toEqual(['TypeError', `\`fields\` is ${kind}, not an object`]);
  });

  it.each<[unknown, string | null]>([
    ['the whole\nof it', 'the whole\nof it'],
    ['', ''],
    [null, null],
    [undefined, null],
  ])('holds the `detail` %j as %j', (detail, held) => {
    expect(make({ ...REQUIRED, detail })().detail).toBe(held);
  });

  it.each<[unknown, string]>([
    [5, 'a number'],
    [0, 'a number'],
    [false, 'a boolean'],
    [['d'], 'an array'],
    [{}, 'an object'],
  ])('refuses a `detail` that is neither a string nor null: %j', (detail, kind) => {
    expect(thrown(make({ ...REQUIRED, detail }))).toEqual([
      'TypeError',
      `\`detail\` is ${kind}, not a string or null`,
    ]);
  });

  it('copies the `detail` of a diagnostic that is given as its fields', () => {
    const original = new Diagnostic({ ...REQUIRED, detail: 'whole' });

    expect(new Diagnostic(original).detail).toBe('whole');
  });

  it('takes a severity this package does not know', () => {
    expect(new Diagnostic({ ...REQUIRED, severity: 'fatal' }).severity).toBe('fatal');
  });
});

const OBJECTS = ['args', 'location', 'decidedBy', 'fix'] as const;

/** What `new Diagnostic` holds at `key` when `value` is given for it. */
const kept = (key: (typeof OBJECTS)[number], value: unknown) =>
  new Diagnostic({ ...REQUIRED, [key]: value })[key];

describe.each(OBJECTS)('the `%s` of a Diagnostic', (key) => {
  const refused = (value: unknown) => thrown(make({ ...REQUIRED, [key]: value }));

  it.each<[string, unknown, string]>([
    ['a string', 'abc', 'a string'],
    ['an empty string', '', 'a string'],
    ['a number', 5, 'a number'],
    ['0', 0, 'a number'],
    ['false', false, 'a boolean'],
    ['a function', () => 1, 'a function'],
    ['an array', [], 'an array'],
    ['a Date', new Date(0), 'a Date instance'],
    ['a Map', new Map([['a', 1]]), 'a Map instance'],
    ['a Diagnostic', new Diagnostic(REQUIRED), 'a Diagnostic instance'],
    ['an object that inherits keys', inheriting({ a: 1 }), 'an object that inherits keys'],
    ['a JSON.rawJSON value', rawJson('1'), 'a JSON.rawJSON value'],
  ])('is not %s', (_, value, kind) => {
    expect(refused(value)).toEqual(['TypeError', `\`${key}\` is ${kind}, not a plain object`]);
  });

  it.each<[string, unknown, string, string]>([
    [
      'a Date',
      { a: [new Date(0)] },
      'TypeError',
      '/a/0" is a Date instance, which is no JSON value',
    ],
    ['a function', { a: () => 1 }, 'TypeError', '/a" is a function, which is no JSON value'],
    ['a BigInt', { a: 1n }, 'TypeError', '/a" is a bigint, which is no JSON value'],
    [
      'an undefined element',
      { a: [undefined] },
      'TypeError',
      '/a/0" is undefined, which is no JSON value',
    ],
    ['NaN', { a: Number.NaN }, 'RangeError', '/a" is NaN, which JSON has no number for'],
    ['an infinity', { a: 1 / 0 }, 'RangeError', '/a" is Infinity, which JSON has no number for'],
    ['a symbol key', { [Symbol('s')]: 1 }, 'TypeError', '" has the symbol key Symbol(s)'],
    [
      'a symbol key inside',
      { a: { [Symbol('s')]: 1 } },
      'TypeError',
      '/a" has the symbol key Symbol(s)',
    ],
  ])('does not hold %s', (_, value, type, message) => {
    expect(refused(value)).toEqual([type, `the value at "/${key}${message}`]);
  });

  it('does not hold an object that contains itself', () => {
    const cyclic: Record<string, unknown> = {};
    cyclic.a = { b: cyclic };
    expect(refused(cyclic)).toEqual([
      'TypeError',
      `the value at "/${key}/a/b" refers to an object that contains it`,
    ]);
  });

  it.each<[string, unknown]>([
    ['with no prototype', dictionary({ a: 1 })],
    ['a bundler makes of a module', bundled({ a: 1 })],
  ])('takes an object %s, and holds an ordinary one', (_, value) => {
    expect(kept(key, value)).toStrictEqual({ a: 1 });
  });

  it('is a copy frozen at every level, and the object given is left as it was', () => {
    const list = [{ c: 2 }];
    const given = { a: { b: 1 }, list };

    const held = kept(key, given) as typeof given;
    given.a.b = 9;
    list.push({ c: 3 });

    expect(held).toStrictEqual({ a: { b: 1 }, list: [{ c: 2 }] });
    expect([held, held.a, held.list, held.list[0]].every(Object.isFrozen)).toBe(true);
    expect([given, given.a, list, list[0]].some(Object.isFrozen)).toBe(false);
  });

  it('leaves out a key that is undefined, at any depth, and holds null, false and an empty string', () => {
    expect(
      kept(key, { a: undefined, b: { c: undefined, d: null, e: false, f: '' } }),
    ).toStrictEqual({
      b: { d: null, e: false, f: '' },
    });
  });

  it('holds a lone surrogate as it is, in a key too', () => {
    const value = { a: '\uD800', '\uDC00': ['x\uDBFF'], '\uFFFD': 1 };

    const held = kept(key, value) as typeof value;

    expect(Object.entries(held)).toStrictEqual(Object.entries(value));
  });

  it('holds a key named `__proto__` as any other', () => {
    const held = kept(key, JSON.parse('{"__proto__":{"a":1}}')) as object;

    expect(Object.entries(held)).toStrictEqual([['__proto__', { a: 1 }]]);
    expect(Object.getPrototypeOf(held)).toBe(Object.prototype);
  });

  it('holds -0', () => {
    expect(kept(key, { a: [-0], b: -0 })).toStrictEqual({ a: [-0], b: -0 });
  });

  it('holds an array when Array.prototype has a toJSON', () => {
    withHidden(Array.prototype, 'toJSON', () => 'text');
    try {
      expect(kept(key, { a: [1, [2]] })).toStrictEqual({ a: [1, [2]] });
    } finally {
      Reflect.deleteProperty(Array.prototype, 'toJSON');
    }
  });

  it('holds a key of Object.prototype when that is frozen', () => {
    const value = JSON.parse('{"toString":1,"a":{"valueOf":[2],"__proto__":3}}');

    const held = withReadOnlyPrototype(() => kept(key, value)) as typeof value;

    expect(Object.entries(held)).toStrictEqual(Object.entries(value));
    expect(Object.entries(held.a)).toStrictEqual([
      ['valueOf', [2]],
      ['__proto__', 3],
    ]);
  });

  it('reads a getter once', () => {
    let reads = 0;
    const value = {
      get a() {
        reads += 1;
        return reads;
      },
    };

    expect(kept(key, value)).toStrictEqual({ a: 1 });
    expect(reads).toBe(1);
  });

  it('may be nested more than 100 deep', () => {
    const json = `${'{"a":'.repeat(150)}1${'}'.repeat(150)}`;

    expect(JSON.stringify(kept(key, JSON.parse(json)))).toBe(json);
  });

  it('is read after the three strings are checked', () => {
    expect(thrown(make({ ...REQUIRED, message: 5, [key]: 5 }))).toEqual([
      'TypeError',
      '`message` is a number, not a string',
    ]);
  });
});

it('names the first of two wrong fields, in the order of their declaration', () => {
  const names = OBJECTS.map((_, i) => {
    const wrong = Object.fromEntries(OBJECTS.slice(i).map((key) => [key, 5]));
    return thrown(make({ ...REQUIRED, ...wrong }))[1];
  });

  expect(names).toEqual(OBJECTS.map((key) => `\`${key}\` is a number, not a plain object`));
});

describe('null and undefined', () => {
  it.each(['args', 'location'])('`%s` is not null', (key) => {
    expect(thrown(make({ ...REQUIRED, [key]: null }))).toEqual([
      'TypeError',
      `\`${key}\` is null, not a plain object`,
    ]);
  });

  it('gives what a key that is left out gives', () => {
    const undefinedOnes = Object.fromEntries(OBJECTS.map((key) => [key, undefined]));
    const given = { ...REQUIRED, ...undefinedOnes, decidedBy: null, fix: null };

    expect(make({ ...REQUIRED, ...undefinedOnes })()).toStrictEqual(new Diagnostic(REQUIRED));
    expect(make(given)()).toStrictEqual(new Diagnostic(REQUIRED));
  });

  it('are frozen empty objects for `args` and `location` that are left out', () => {
    const { args, location } = new Diagnostic(REQUIRED);

    expect([args, location].map(Object.isFrozen)).toEqual([true, true]);
  });
});
