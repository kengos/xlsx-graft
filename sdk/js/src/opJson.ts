/**
 * The JSON of an op, or of a value inside one, throwing for a value that
 * JSON.stringify would leave out, or write as another value, without an error
 * (`undefined`, NaN, a `Date`), and for an enumerable symbol key of an
 * object, which it would leave out. -0 is written as 0. A value is read once,
 * and what is written is the copy that was checked. The values of the policy and
 * of the rules ({@link checked}) and of a diagnostic ({@link kept}) are copied
 * here too. Not exported from the package.
 */

import * as quoted from './quoted.js';

/**
 * `op` as one line of JSON. Throws a TypeError for `undefined` anywhere, for a
 * value of a type JSON does not have (a BigInt, a function, a symbol, an
 * instance of a class such as a `Date` or a `Map`), for an object that contains
 * itself and for an enumerable symbol key of an object, and a RangeError for
 * NaN, an infinity or a string (a key too) with a lone surrogate.
 */
export function line(op: unknown): string {
  return JSON.stringify(copy(op, ''));
}

/**
 * As {@link line}, but a key of an object whose value is `undefined` is left
 * out; an element of an array that is `undefined` is still a TypeError.
 * `pointer` is where `value` is in the op, for the message of the error.
 */
export function omitting(value: unknown, pointer = ''): string {
  return JSON.stringify(copy(value, pointer, 'any'));
}

/**
 * Which keys of an object may have the value `undefined`, at any depth: every
 * key, or the keys listed. JSON.stringify leaves such a key out.
 */
export type Omitted = 'any' | readonly string[];

/**
 * A copy of `value` to write as JSON: `value` is read once, and the copy holds
 * what was read and checked. A key that `omitted` lets be `undefined` is
 * `undefined` in the copy too. A `toJSON` method is not called: in a plain object
 * an own enumerable one is refused as any function is, and any other, one of an
 * array included, is not read.
 *
 * Throws as {@link line} does for the first value in `value` that must not be
 * written. `pointer` is where `value` is in the op.
 */
export function copy(value: unknown, pointer: string, omitted: Omitted = []): unknown {
  const allowed = { undefinedKeys: omitted, loneSurrogates: 'refused', depth: Infinity } as const;
  return walk(value, pointer, allowed, new Set());
}

/**
 * Throws as {@link copy} does for `value`, a string, a number, a boolean or
 * `null`, which needs no copy: write the {@link copy} of any other value.
 */
export function check(value: unknown, pointer: string): void {
  copy(value, pointer);
}

/**
 * How many objects and arrays, each in the one before it, there may be, the
 * policy or the rules being the first. The engine's JSON parser refuses 128 of
 * them, and the JSON sent has a few around the value.
 */
const MAX_DEPTH = 100;

/**
 * As {@link copy} with every key let be `undefined`, but a lone surrogate in a
 * string (a key too) is U+FFFD in the copy: the engine's JSON parser refuses the
 * escape JSON.stringify makes of one (`\ud800`), and a refusal of the options is
 * the engine's INVALID_ARG, which is a bug of this package, not of the caller.
 *
 * Throws as {@link omitting} does for `value`, except for a lone surrogate, and
 * a RangeError for an object or an array inside {@link MAX_DEPTH} others.
 * `pointer` is where the messages say `value` is.
 */
export function checked(value: unknown, pointer: string): unknown {
  const allowed: Allowed = { undefinedKeys: 'any', loneSurrogates: 'replaced', depth: MAX_DEPTH };
  return walk(value, pointer, allowed, new Set());
}

/**
 * As {@link copy} with every key let be `undefined`, but a lone surrogate in a
 * string (a key too) is in the copy as it is.
 *
 * Throws as {@link omitting} does for `value`, except for a lone surrogate.
 * `pointer` is where the messages say `value` is.
 */
export function kept(value: unknown, pointer: string): unknown {
  const allowed: Allowed = { undefinedKeys: 'any', loneSurrogates: 'kept', depth: Infinity };
  return walk(value, pointer, allowed, new Set());
}

/**
 * Whether `value` is a plain object, of this realm or another: not an array or a
 * `JSON.rawJSON` value, and its prototype is `null`, the `Object.prototype` of
 * this realm, or an object with no prototype of its own and no enumerable key.
 * So every enumerable key of a plain object is its own, unless a key was added
 * to this realm's `Object.prototype`. A key that is not enumerable, its own or
 * inherited, does not count.
 */
export function isPlainObject(value: unknown): value is Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    return false;
  }
  const prototype = Object.getPrototypeOf(value);
  if (prototype === null) {
    return !isRawJson(value);
  }
  return prototype === Object.prototype || showsNoKey(prototype);
}

// Whether `value` is what `JSON.rawJSON` returns: JSON.stringify writes the
// text it was made from, not its key.
function isRawJson(value: object): boolean {
  // The types of ES2024 do not have it.
  return (JSON as unknown as { isRawJSON(value: unknown): boolean }).isRawJSON(value);
}

// Whether `prototype` is the last of its chain and has no enumerable key: the
// `Object.prototype` of another realm, or an empty prototype.
function showsNoKey(prototype: object): boolean {
  return (
    Object.getPrototypeOf(prototype) === null &&
    Object.keys(prototype).length === 0 &&
    symbolKey(prototype) === undefined
  );
}

/**
 * An object with the enumerable keys of the plain object `value`, each value
 * read once and not checked. Throws a TypeError for an enumerable symbol key.
 * `pointer` is where `value` is in the op.
 */
export function shallowCopy(
  value: Record<string, unknown>,
  pointer: string,
): Record<string, unknown> {
  refuseSymbolKey(value, pointer);
  return { ...value };
}

function refuseSymbolKey(value: object, pointer: string): void {
  const symbol = symbolKey(value);
  if (symbol !== undefined) {
    throw new TypeError(`${at(pointer)} has the symbol key ${quoted.of(String(symbol))}`);
  }
}

/** The first own symbol key of `value` that is enumerable, if it has one. */
export function symbolKey(value: object): symbol | undefined {
  return Object.getOwnPropertySymbols(value).find((key) =>
    Object.prototype.propertyIsEnumerable.call(value, key),
  );
}

/**
 * What `value` is, as the message of an error names it: `undefined`, `null`,
 * `a bigint`, `an array`, `an object` for a plain object, `a JSON.rawJSON value`,
 * `an object that inherits keys` for one that is not plain for that alone,
 * `a Date instance`, `an Error instance` (`an` before the name of a class that
 * starts with A, E, I or O; a name that starts with U, such as `Uint8Array` or
 * `URL`, is mostly read with a consonant first).
 */
export function kind(value: unknown): string {
  if (value === undefined || value === null) {
    return String(value);
  }
  if (typeof value !== 'object') {
    return `a ${typeof value}`;
  }
  if (Array.isArray(value)) {
    return 'an array';
  }
  if (isPlainObject(value)) {
    return 'an object';
  }
  const prototype = Object.getPrototypeOf(value);
  if (prototype === null) {
    return 'a JSON.rawJSON value';
  }
  if (Object.getPrototypeOf(prototype) === null) {
    return 'an object that inherits keys';
  }
  const name = className(prototype);
  return `${/^[aeio]/i.test(name) ? 'an' : 'a'} ${name} instance`;
}

// The name of the class of `prototype`, `class` when it has none (the
// constructor of a generator object has an empty name) or reading it throws, as
// it does when there is no constructor.
function className(prototype: { constructor: { name: unknown } }): string {
  try {
    const name = prototype.constructor.name;
    return typeof name === 'string' && name !== '' ? name : 'class';
  } catch {
    return 'class';
  }
}

/** `key` of an object as a JSON pointer writes it. */
export function escapeKey(key: string): string {
  return key.replaceAll('~', '~0').replaceAll('/', '~1');
}

/**
 * How the message of an error names the value at the JSON pointer `pointer`,
 * whose keys are the caller's: the pointer as a whole is {@link quoted.of}.
 */
export function at(pointer: string): string {
  return `the value at "${quoted.of(pointer)}"`;
}

// What a walk lets through: the keys that may be `undefined`, what becomes of a
// lone surrogate in a string or a key (`replaced` is U+FFFD in the copy), and
// how many objects and arrays may be each in the one before it.
interface Allowed {
  readonly undefinedKeys: Omitted;
  readonly loneSurrogates: 'refused' | 'replaced' | 'kept';
  readonly depth: number;
}

// `new Copy()` makes the copy of an object. It inherits nothing, not even the
// setter of `__proto__`, so any key can be assigned. Object.create(null) is the
// same, but V8 takes longer to read it and to write it as JSON.
function Empty(): void {}
Empty.prototype = Object.create(null);
const Copy = Empty as unknown as new () => Record<string, unknown>;

// Returns a copy of `value`, made of what the walk read and checked. `seen`
// holds the objects and arrays that contain `value`.
function walk(value: unknown, pointer: string, allowed: Allowed, seen: Set<object>): unknown {
  if (value === null || typeof value === 'boolean') {
    return value;
  }
  if (typeof value === 'string') {
    if (allowed.loneSurrogates === 'refused' && !value.isWellFormed()) {
      throw new RangeError(`${at(pointer)} is a string with a lone surrogate`);
    }
    return copyText(value, allowed);
  }
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) {
      throw new RangeError(`${at(pointer)} is ${value}, which JSON has no number for`);
    }
    return value;
  }
  if (typeof value !== 'object') {
    throw new TypeError(`${at(pointer)} is ${kind(value)}, which is no JSON value`);
  }
  if (seen.has(value)) {
    throw new TypeError(`${at(pointer)} refers to an object that contains it`);
  }
  if (seen.size >= allowed.depth) {
    throw new RangeError(`${at(pointer)} is ${kind(value)} nested more than ${allowed.depth} deep`);
  }
  seen.add(value);
  const copy = Array.isArray(value)
    ? walkArray(value, pointer, allowed, seen)
    : walkObject(value, pointer, allowed, seen);
  seen.delete(value);
  return copy;
}

function walkArray(
  value: readonly unknown[],
  pointer: string,
  allowed: Allowed,
  seen: Set<object>,
): unknown[] {
  const copy: unknown[] = [];
  // By index, so a hole of the array is seen as `undefined`.
  for (let i = 0; i < value.length; i++) {
    copy.push(walk(value[i], `${pointer}/${i}`, allowed, seen));
  }
  return copy;
}

function walkObject(value: object, pointer: string, allowed: Allowed, seen: Set<object>): object {
  if (!isPlainObject(value)) {
    throw new TypeError(`${at(pointer)} is ${kind(value)}, which is no JSON value`);
  }
  refuseSymbolKey(value, pointer);
  const copy = new Copy();
  for (const key of Object.keys(value)) {
    if (allowed.loneSurrogates === 'refused' && !key.isWellFormed()) {
      throw new RangeError(`${at(pointer)} has a key with a lone surrogate`);
    }
    const member = value[key];
    if (member === undefined && mayBeUndefined(key, allowed)) {
      // JSON.stringify leaves it out, and a walk of the copy sees it. The copy has
      // the key already when a lone surrogate before it became U+FFFD.
      if (!(key in copy)) {
        copy[key] = undefined;
      }
      continue;
    }
    copy[copyText(key, allowed)] = walk(member, `${pointer}/${escapeKey(key)}`, allowed, seen);
  }
  return copy;
}

// `text`, a string or a key the walk let through, as the copy holds it.
function copyText(text: string, { loneSurrogates }: Allowed): string {
  return loneSurrogates === 'replaced' ? text.toWellFormed() : text;
}

function mayBeUndefined(key: string, { undefinedKeys }: Allowed): boolean {
  return undefinedKeys === 'any' || undefinedKeys.includes(key);
}
