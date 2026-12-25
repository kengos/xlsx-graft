import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import * as optionKeys from '../src/optionKeys.js';
import { thrown } from './support/thrown.js';

const KEYS = ['style', 'modified'];
const check = (given: unknown) => () => optionKeys.check(given, KEYS, 'options');

class Given {
  style = 'x';
}

describe('optionKeys.check', () => {
  it.each<[string, unknown, string]>([
    ['a Map', new Map([['style', 'x']]), 'a Map instance'],
    ['a Set', new Set(), 'a Set instance'],
    ['a Date', new Date(0), 'a Date instance'],
    ["an instance of a caller's class", new Given(), 'a Given instance'],
    [
      'an object that inherits an option from another object',
      Object.create({ modified: new Date(0) }),
      'an Object instance',
    ],
  ])('refuses %s, whose keys are all options', (_, given, what) => {
    expect(thrown(check(given))).toEqual([
      'TypeError',
      `\`options\` is ${what}, not a plain object`,
    ]);
  });

  it('names a key that is no option before it refuses an object that is not plain', () => {
    expect(thrown(check(Object.create({ create: 1 })))).toEqual([
      'TypeError',
      '`options` has no key `create`',
    ]);
  });

  it('takes a plain object, one with no prototype and one of another realm', () => {
    const bare = Object.assign(Object.create(null), { style: 'x' });
    for (const given of [{}, { style: 'x' }, bare, runInNewContext("({ style: 'x' })")]) {
      expect(check(given)).not.toThrow();
    }
  });
});

describe('optionKeys.read', () => {
  it.each([null, undefined])('gives no key for options that are %s', (options) => {
    expect(optionKeys.read(options, KEYS)).toStrictEqual({});
  });

  it('gives the keys that have a value, in the order of the allowed keys', () => {
    const read = optionKeys.read({ modified: 0, style: false }, KEYS);
    expect(Object.entries(read)).toEqual([
      ['style', false],
      ['modified', 0],
    ]);
    expect(optionKeys.read({ style: null, modified: undefined }, KEYS)).toStrictEqual({});
  });

  it('throws as check does, naming `options`', () => {
    expect(thrown(() => optionKeys.read({ x: 1 }, KEYS))).toEqual([
      'TypeError',
      '`options` has no key `x`',
    ]);
  });
});
