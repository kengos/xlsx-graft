/**
 * Options for which a constructor or a function that loads the addon throws,
 * and rules for which a call of a `Verifier` or a `Writer` throws. Each row of a
 * table holds the description for the test name, the options or the rules, and
 * the message of what is thrown. It is a TypeError, or the class whose name the
 * row holds before the message.
 */

import { withHidden } from './objects.js';

/** A path that has no addon: a call that loads it throws a LibraryNotFoundError. */
export const NO_ADDON = '/nowhere/xlsx_graft.node';

/** For the constructors whose options are `policy` and `addon`: `new Verifier`, `new Writer`. */
export const REFUSED_POLICY_OPTIONS: [string, unknown, string][] = [
  [
    'options with a key that is not an option',
    { polcy: {}, addon: NO_ADDON },
    '`options` has no key `polcy`',
  ],
  [
    'options with a key that is not an option, the value of that key being undefined',
    { polcy: undefined, addon: NO_ADDON },
    '`options` has no key `polcy`',
  ],
  [
    'options that are a Map',
    new Map([['policy', { failOn: 'warn' }]]),
    '`options` is a Map instance, not a plain object',
  ],
  [
    'options that inherit an option from another object',
    Object.create({ policy: { failOn: 'warn' }, addon: NO_ADDON }),
    '`options` is an Object instance, not a plain object',
  ],
  ['options that are a string', NO_ADDON, '`options` is not an object'],
  ['options that are null', null, '`options` is not an object'],
  [
    'a policy that is a Map',
    { policy: new Map([['failOn', 'warn']]), addon: NO_ADDON },
    '`policy` is a Map instance, not a plain object',
  ],
  [
    'a policy that inherits a key from another object',
    { policy: Object.create({ failOn: 'warn' }), addon: NO_ADDON },
    '`policy` is an Object instance, not a plain object',
  ],
  [
    'a policy that is a string',
    { policy: 'warn', addon: NO_ADDON },
    '`policy` is a string, not a plain object',
  ],
  [
    'a policy that is an empty string',
    { policy: '', addon: NO_ADDON },
    '`policy` is a string, not a plain object',
  ],
  [
    'a policy that is an array',
    { policy: [], addon: NO_ADDON },
    '`policy` is an array, not a plain object',
  ],
];

class Money {}

const cyclic: Record<string, unknown> = {};
cyclic.self = cyclic;

/** As {@link REFUSED_POLICY_OPTIONS}, for a policy that holds a value JSON does not have. */
export const REFUSED_POLICY_VALUES: [string, unknown, 'TypeError' | 'RangeError', string][] = (
  [
    [
      'a Map',
      { maxEntries: new Map([['a', 1]]) },
      'TypeError',
      'the value at "/policy/maxEntries" is a Map instance, which is no JSON value',
    ],
    [
      'a Set',
      { maxEntries: new Set([1]) },
      'TypeError',
      'the value at "/policy/maxEntries" is a Set instance, which is no JSON value',
    ],
    [
      'a Date',
      { maxEntries: new Date(0) },
      'TypeError',
      'the value at "/policy/maxEntries" is a Date instance, which is no JSON value',
    ],
    [
      'an instance of a class of the caller',
      { maxEntries: new Money() },
      'TypeError',
      'the value at "/policy/maxEntries" is a Money instance, which is no JSON value',
    ],
    [
      'a number in a Number object',
      { maxEntries: Object(1) },
      'TypeError',
      'the value at "/policy/maxEntries" is a Number instance, which is no JSON value',
    ],
    [
      'a function',
      { maxEntries: () => 1 },
      'TypeError',
      'the value at "/policy/maxEntries" is a function, which is no JSON value',
    ],
    [
      'an object with an enumerable toJSON method',
      { maxEntries: { toJSON: () => 1 } },
      'TypeError',
      'the value at "/policy/maxEntries/toJSON" is a function, which is no JSON value',
    ],
    [
      'a symbol',
      { maxEntries: Symbol('s') },
      'TypeError',
      'the value at "/policy/maxEntries" is a symbol, which is no JSON value',
    ],
    [
      'a BigInt',
      { maxEntries: 1n },
      'TypeError',
      'the value at "/policy/maxEntries" is a bigint, which is no JSON value',
    ],
    [
      'an array with an element that is undefined',
      { maxEntries: [undefined] },
      'TypeError',
      'the value at "/policy/maxEntries/0" is undefined, which is no JSON value',
    ],
    [
      'an array with a hole',
      { maxEntries: new Array(1) },
      'TypeError',
      'the value at "/policy/maxEntries/0" is undefined, which is no JSON value',
    ],
    [
      'an object that contains itself',
      cyclic,
      'TypeError',
      'the value at "/policy/self" refers to an object that contains it',
    ],
    [
      'NaN',
      { maxEntries: Number.NaN },
      'RangeError',
      'the value at "/policy/maxEntries" is NaN, which JSON has no number for',
    ],
    [
      'an infinity',
      { maxEntries: Number.POSITIVE_INFINITY },
      'RangeError',
      'the value at "/policy/maxEntries" is Infinity, which JSON has no number for',
    ],
    [
      'a function in an object in an array in an object',
      { maxEntries: { 'a/b': [1, { c: () => 1 }] } },
      'TypeError',
      'the value at "/policy/maxEntries/a~1b/1/c" is a function, which is no JSON value',
    ],
  ] as const
).map(([name, policy, type, message]) => [name, { policy, addon: NO_ADDON }, type, message]);

/** Rules that hold a value JSON does not have. */
export const REFUSED_RULE_VALUES: [string, unknown, 'TypeError' | 'RangeError', string][] = [
  [
    'a function',
    { allowFunctions: () => 1 },
    'TypeError',
    'the value at "/rules/allowFunctions" is a function, which is no JSON value',
  ],
  [
    'a Set',
    { allowParts: new Set(['macro']) },
    'TypeError',
    'the value at "/rules/allowParts" is a Set instance, which is no JSON value',
  ],
  [
    'a BigInt',
    { allowFunctions: [1n] },
    'TypeError',
    'the value at "/rules/allowFunctions/0" is a bigint, which is no JSON value',
  ],
  [
    'an array with an element that is undefined',
    { allowFunctions: ['SEQUENCE', undefined] },
    'TypeError',
    'the value at "/rules/allowFunctions/1" is undefined, which is no JSON value',
  ],
  [
    'NaN',
    { allowFunctions: Number.NaN },
    'RangeError',
    'the value at "/rules/allowFunctions" is NaN, which JSON has no number for',
  ],
  [
    'a symbol in an object in an array',
    { allowParts: [{ a: Symbol('s') }] },
    'TypeError',
    'the value at "/rules/allowParts/0/a" is a symbol, which is no JSON value',
  ],
  [
    'a function, its key not enumerable',
    withHidden({}, 'allowFunctions', () => 1),
    'TypeError',
    'the value at "/rules/allowFunctions" is a function, which is no JSON value',
  ],
];

/** For the constructor and the function whose one option is `addon`: `new Viewer`, `version`. */
export const REFUSED_ADDON_OPTIONS: [string, unknown, string][] = [
  [
    'options with a key that is not an option',
    { adon: 'x', addon: NO_ADDON },
    '`options` has no key `adon`',
  ],
  [
    'options with a key that is not an option, the value of that key being undefined',
    { adon: undefined, addon: NO_ADDON },
    '`options` has no key `adon`',
  ],
  [
    'options that are a Map',
    new Map([['addon', NO_ADDON]]),
    '`options` is a Map instance, not a plain object',
  ],
  [
    'options that inherit an option from another object',
    Object.create({ addon: NO_ADDON }),
    '`options` is an Object instance, not a plain object',
  ],
  ['options that are a string', NO_ADDON, '`options` is not an object'],
  ['options that are null', null, '`options` is not an object'],
];
