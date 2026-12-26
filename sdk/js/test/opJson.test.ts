import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import * as opJson from '../src/opJson.js';
import { thrown } from './support/thrown.js';

const cyclic: Record<string, unknown> = {};
cyclic.self = cyclic;

describe('opJson.line', () => {
  it('writes the JSON values as JSON.stringify does, non-ASCII text not escaped', () => {
    const op = { op: 'cell', value: [null, true, 1.5, 'あ'], 'a/b': {}, big: 2 ** 60 };
    expect(opJson.line(op)).toBe(
      '{"op":"cell","value":[null,true,1.5,"あ"],"a/b":{},"big":1152921504606847000}',
    );
    expect(opJson.line(null)).toBe('null');
  });

  it('writes a plain object with no prototype or of another realm, and a shared object', () => {
    const bare = Object.assign(Object.create(null), { a: 1 });
    const foreign = runInNewContext('({ b: [2] })');
    expect(opJson.line({ bare, foreign, again: bare })).toBe(
      '{"bare":{"a":1},"foreign":{"b":[2]},"again":{"a":1}}',
    );
  });

  it.each<[string, unknown, ErrorConstructor, string]>([
    ['undefined itself', undefined, TypeError, 'the value at "" is undefined'],
    ['a key that is undefined', { a: undefined }, TypeError, 'the value at "/a" is undefined'],
    ['an element that is undefined', { a: [1, undefined] }, TypeError, '"/a/1" is undefined'],
    ['a hole of an array', { a: new Array(1) }, TypeError, '"/a/0" is undefined'],
    ['a BigInt', { cells: [{ date: 1n }] }, TypeError, '"/cells/0/date" is a bigint'],
    ['a function', { toJSON: () => 1 }, TypeError, '"/toJSON" is a function'],
    ['a symbol', { a: Symbol('s') }, TypeError, '"/a" is a symbol'],
    ['a Date', { 'a/~': new Date(0) }, TypeError, '"/a~1~0" is a Date instance'],
    ['a Map', { a: new Map() }, TypeError, 'is a Map instance'],
    ['a class instance', { a: new (class Money {})() }, TypeError, 'is a Money instance'],
    [
      'an object with no constructor name',
      Object.create(Object.create({ constructor: null })),
      TypeError,
      'is a class instance',
    ],
    ['an object that contains itself', cyclic, TypeError, '"/self" refers to an object'],
    ['NaN', { a: Number.NaN }, RangeError, '"/a" is NaN'],
    ['an infinity', { a: -1 / 0 }, RangeError, '"/a" is -Infinity'],
    ['a lone surrogate', { a: '\uD800' }, RangeError, '"/a" is a string with a lone surrogate'],
    ['a key with a lone surrogate', { '\uDC00': 1 }, RangeError, 'has a key with a lone surrogate'],
  ])('refuses %s', (_, op, type, message) => {
    expect(() => opJson.line(op)).toThrow(type);
    expect(() => opJson.line(op)).toThrow(message);
  });
});

describe('opJson.omitting', () => {
  it('leaves out a key whose value is undefined, at any depth', () => {
    expect(opJson.omitting({ a: undefined, b: { c: undefined, d: 1 } })).toBe('{"b":{"d":1}}');
  });

  it('refuses an element that is undefined, naming where it is under the pointer', () => {
    expect(() => opJson.omitting({ a: [undefined] }, '/default')).toThrow(
      'the value at "/default/a/0" is undefined',
    );
  });
});

describe('opJson.check', () => {
  it('lets the keys listed be undefined, at any depth, and no other', () => {
    expect(() => opJson.check({ a: undefined, b: { a: undefined } }, '', ['a'])).not.toThrow();
    expect(thrown(() => opJson.check({ a: undefined, c: undefined }, '/x', ['a']))).toEqual([
      'TypeError',
      'the value at "/x/c" is undefined, which is no JSON value',
    ]);
    expect(thrown(() => opJson.check({ a: undefined }, ''))).toEqual([
      'TypeError',
      'the value at "/a" is undefined, which is no JSON value',
    ]);
  });
});

describe('opJson.checked', () => {
  it('returns a copy that JSON.stringify writes as it writes the value', () => {
    const shared = { z: [null, true, -1.5, 'あ'] };
    const value = { b: shared, 2: 'x', 1: [shared, []], bare: Object.create(null) };
    const copy = opJson.checked(value, '');
    shared.z.push('added later');
    expect(JSON.stringify(copy)).toBe(
      '{"1":[{"z":[null,true,-1.5,"あ"]},[]],"2":"x","b":{"z":[null,true,-1.5,"あ"]},"bare":{}}',
    );
    expect([opJson.checked(null, ''), opJson.checked('a', '')]).toEqual([null, 'a']);
  });

  it('leaves out a key that is undefined, and writes a lone surrogate as U+FFFD, a key too', () => {
    const value = { a: undefined, b: [{ c: undefined }], '\uD800': '\uDC00' };
    expect(JSON.stringify(opJson.checked(value, ''))).toBe('{"b":[{}],"\uFFFD":"\uFFFD"}');
  });

  it('reads an element of an array once', () => {
    let reads = 0;
    const list = Object.defineProperty([], 0, {
      enumerable: true,
      get: () => {
        reads += 1;
        return reads;
      },
    });
    expect(JSON.stringify(opJson.checked(list, ''))).toBe('[1]');
    expect(reads).toBe(1);
  });

  it('refuses the other values that opJson.omitting refuses, naming where they are', () => {
    expect(thrown(() => opJson.checked({ a: [undefined] }, '/policy'))).toEqual([
      'TypeError',
      'the value at "/policy/a/0" is undefined, which is no JSON value',
    ]);
    expect(thrown(() => opJson.checked(Number.NaN, '/rules'))).toEqual([
      'RangeError',
      'the value at "/rules" is NaN, which JSON has no number for',
    ]);
  });
});

describe('opJson.isPlainObject', () => {
  it('is true for an object with no prototype or an Object.prototype, of any realm', () => {
    const values = [{}, Object.create(null), runInNewContext('({})')];
    expect(values.map(opJson.isPlainObject)).toEqual([true, true, true]);
    const others = [[], null, 'a', 1, new Date(0), new Map()];
    expect(others.map(opJson.isPlainObject)).toEqual([false, false, false, false, false, false]);
  });
});

describe('opJson.kind', () => {
  it('names what a value is', () => {
    const values = [undefined, null, 'a', 1, true, 1n, [], {}, new Date(0), (function* () {})()];
    expect(values.map(opJson.kind)).toEqual([
      'undefined',
      'null',
      'a string',
      'a number',
      'a boolean',
      'a bigint',
      'an array',
      'an object',
      'a Date instance',
      'a class instance',
    ]);
  });
});

describe('opJson.kind of an instance of a class', () => {
  class Order {}
  it.each<[unknown, string]>([
    [new ArrayBuffer(0), 'an ArrayBuffer instance'],
    [new Error('x'), 'an Error instance'],
    [Object.create({}), 'an Object instance'],
    [new Order(), 'an Order instance'],
    [new (class item {})(), 'an item instance'],
    [new Map(), 'a Map instance'],
    [new Date(0), 'a Date instance'],
    [new Uint8Array(), 'a Uint8Array instance'],
    [new URL('file:///'), 'a URL instance'],
  ])('puts the article before the name of the class: %o', (value, named) => {
    expect(opJson.kind(value)).toBe(named);
  });
});
