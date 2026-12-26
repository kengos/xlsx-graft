/**
 * Options for which a constructor or a function that loads the addon throws a
 * TypeError. Each row of a table holds the description for the test name, the
 * options, and the message of that TypeError.
 */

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
