import { describe, expect, it } from 'vitest';
import { Diagnostic } from '../src/index.js';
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
      args: {},
      location: {},
      decidedBy: null,
      fix: null,
    });
  });

  it.each<[string, unknown[]]>([
    ['null', [null]],
    ['no argument', []],
  ])('throws a TypeError that names `fields` for %s', (_, args) => {
    expect(() => make(...args)()).toThrow(TypeError);
    expect(() => make(...args)()).toThrow(/fields/);
  });
});
