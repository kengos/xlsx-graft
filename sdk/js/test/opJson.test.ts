import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import * as opJson from '../src/opJson.js';
import {
  bundled,
  dictionary,
  extendingNull,
  inheriting,
  rawJson,
  withHidden,
  withReadOnlyPrototype,
} from './support/objects.js';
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

describe('opJson.copy', () => {
  it('lets the keys listed be undefined, at any depth, and no other', () => {
    const value = { a: undefined, b: { a: undefined } };
    expect(JSON.stringify(opJson.copy(value, '', ['a']))).toBe('{"b":{}}');
    expect(thrown(() => opJson.copy({ a: undefined, c: undefined }, '/x', ['a']))).toEqual([
      'TypeError',
      'the value at "/x/c" is undefined, which is no JSON value',
    ]);
    expect(thrown(() => opJson.copy({ a: undefined }, ''))).toEqual([
      'TypeError',
      'the value at "/a" is undefined, which is no JSON value',
    ]);
  });

  it('has the keys in the order of the value, one named `__proto__` too', () => {
    const value = JSON.parse('{"b":1,"__proto__":{"c":[2]},"a":3}');
    expect(JSON.stringify(opJson.copy(value, ''))).toBe('{"b":1,"__proto__":{"c":[2]},"a":3}');
  });

  it('inherits no key, and calls no setter of `__proto__`', () => {
    const copy = opJson.copy(JSON.parse('{"__proto__":{"c":2}}'), '') as Record<string, unknown>;
    expect(Object.keys(copy)).toEqual(['__proto__']);
    expect(['toString' in copy, 'constructor' in copy, 'c' in copy]).toEqual([false, false, false]);
  });

  it('may have a key of an Object.prototype that is frozen', () => {
    const value = { toString: 1, constructor: { valueOf: 'a' } };
    expect(withReadOnlyPrototype(() => JSON.stringify(opJson.copy(value, '')))).toBe(
      '{"toString":1,"constructor":{"valueOf":"a"}}',
    );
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
    const same = { '\uD800': 1, '\uFFFD': undefined };
    expect(JSON.stringify(opJson.checked(same, ''))).toBe('{"\uFFFD":1}');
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

describe('opJson.isPlainObject given a prototype of the caller', () => {
  it('is true when the prototype is the last of its chain and shows no key', () => {
    const values = [
      dictionary({ a: 1 }),
      extendingNull({ a: 1 }),
      inheriting(withHidden({}, 'a', 1)),
      inheriting(Object.defineProperty({}, Symbol('x'), { value: 1 })),
      bundled({ a: 1 }),
      Math,
    ];
    expect(values.map(opJson.isPlainObject)).toEqual(values.map(() => true));
  });

  it('is false when it shows a key or is not the last, and for a JSON.rawJSON value or an array', () => {
    const values = [
      inheriting({ a: 1 }),
      inheriting({ [Symbol('x')]: 1 }),
      runInNewContext('Object.create(Object.assign(Object.create(null), { a: 1 }))'),
      Object.create({}),
      Object.create(Object.create(Object.create(null))),
      rawJson('1'),
      runInNewContext("JSON.rawJSON('1')"),
      Object.setPrototypeOf([], null),
    ];
    expect(values.map(opJson.isPlainObject)).toEqual(values.map(() => false));
  });

  it('calls no getter of the prototype', () => {
    const prototype = {
      get a(): number {
        throw new Error('a was read');
      },
    };
    expect(opJson.isPlainObject(inheriting(prototype))).toBe(false);
  });

  it('is true only for an object whose every enumerable key is its own', () => {
    // A generator of numbers with a fixed seed, so each run makes the same objects.
    let state = 1;
    const below = (limit: number): number => {
      state = (state * 48271) % 2147483647;
      return state % limit;
    };
    const holder = (target: object): object => {
      for (const key of ['a', 'b', Symbol('x')]) {
        if (below(3) === 0) {
          Object.defineProperty(target, key, { value: 1, enumerable: below(2) === 0 });
        }
      }
      return target;
    };
    class Money {}
    const prototypes = [
      () => Object.prototype,
      () => null,
      () => holder(Object.create(null)),
      () => holder(Object.create(holder(Object.create(null)))),
      () => runInNewContext('Object.prototype'),
      () => Money.prototype,
      () => holder({}),
    ];
    const plain = { true: 0, false: 0 };
    for (let count = 0; count < 2000; count++) {
      const prototype = prototypes[below(prototypes.length)]?.() ?? null;
      const value = holder(Object.create(prototype));
      const isPlain = opJson.isPlainObject(value);
      plain[`${isPlain}`] += 1;
      if (isPlain) {
        const listed: string[] = [];
        for (const key in value) {
          listed.push(key);
        }
        expect(listed).toEqual(Object.keys(value));
      }
    }
    expect(Math.min(plain.true, plain.false)).toBeGreaterThan(500);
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

describe('opJson.kind of an object whose class cannot be named', () => {
  it.each<[string, object]>([
    [
      'the getter `name` throws',
      {
        constructor: {
          get name(): string {
            throw new Error('name was read');
          },
        },
      },
    ],
    [
      'the getter `constructor` throws',
      {
        get constructor(): never {
          throw new Error('constructor was read');
        },
      },
    ],
    ['`name` is not a string', { constructor: { name: 5 } }],
    ['`name` is empty', { constructor: { name: '' } }],
    ['`constructor` is null', { constructor: null }],
  ])('is a class instance: %s', (_, prototype) => {
    expect(opJson.kind(Object.create(prototype))).toBe('a class instance');
  });

  it('names an object that inherits keys, and a JSON.rawJSON value', () => {
    expect(opJson.kind(inheriting({ a: 1 }))).toBe('an object that inherits keys');
    expect(opJson.kind(rawJson('1'))).toBe('a JSON.rawJSON value');
  });
});

describe('opJson.symbolKey', () => {
  it('gives the first own symbol key that is enumerable', () => {
    const [hidden, first, second] = [Symbol('hidden'), Symbol('first'), Symbol('second')];
    const value = Object.defineProperty({ a: 1 }, hidden, { value: 1 });
    expect(opJson.symbolKey(value)).toBeUndefined();
    expect(opJson.symbolKey(Object.assign(value, { [first]: 1, [second]: 1 }))).toBe(first);
    expect(opJson.symbolKey(Object.create(value))).toBeUndefined();
  });
});
