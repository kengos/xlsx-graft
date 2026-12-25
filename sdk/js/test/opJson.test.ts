import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import * as opJson from '../src/opJson.js';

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
