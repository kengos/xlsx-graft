/**
 * The JSON of an op, or of a value inside one, throwing for a value that
 * JSON.stringify would leave out, or write as another value, without an error
 * (`undefined`, NaN, a `Date`). A symbol key is left out, and -0 is written as
 * 0. Not exported from the package.
 */

/**
 * `op` as one line of JSON. Throws a TypeError for `undefined` anywhere, for a
 * value of a type JSON does not have (a BigInt, a function, a symbol, an
 * instance of a class such as a `Date` or a `Map`) and for an object that
 * contains itself, and a RangeError for NaN, an infinity or a string (a key
 * too) with a lone surrogate.
 */
export function line(op: unknown): string {
  check(op, '', false, new Set());
  return JSON.stringify(op);
}

/**
 * As {@link line}, but a key of an object whose value is `undefined` is left
 * out; an element of an array that is `undefined` is still a TypeError.
 * `pointer` is where `value` is in the op, for the message of the error.
 */
export function omitting(value: unknown, pointer = ''): string {
  check(value, pointer, true, new Set());
  return JSON.stringify(value);
}

// Throws for the first value under `value` that must not be written; `seen`
// holds the objects and arrays that contain `value`.
function check(value: unknown, pointer: string, omit: boolean, seen: Set<object>): void {
  if (value === null || typeof value === 'boolean') {
    return;
  }
  if (typeof value === 'string') {
    if (!value.isWellFormed()) {
      throw new RangeError(`${at(pointer)} is a string with a lone surrogate`);
    }
    return;
  }
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) {
      throw new RangeError(`${at(pointer)} is ${value}, which JSON has no number for`);
    }
    return;
  }
  if (typeof value !== 'object') {
    const kind = value === undefined ? 'undefined' : `a ${typeof value}`;
    throw new TypeError(`${at(pointer)} is ${kind}, which is no JSON value`);
  }
  if (seen.has(value)) {
    throw new TypeError(`${at(pointer)} refers to an object that contains it`);
  }
  seen.add(value);
  if (Array.isArray(value)) {
    // By index, so a hole of the array is seen as `undefined`.
    for (let i = 0; i < value.length; i++) {
      check(value[i], `${pointer}/${i}`, omit, seen);
    }
  } else {
    checkObject(value as Record<string, unknown>, pointer, omit, seen);
  }
  seen.delete(value);
}

function checkObject(
  value: Record<string, unknown>,
  pointer: string,
  omit: boolean,
  seen: Set<object>,
): void {
  // A plain object, of this realm or another: its prototype is `null` or an
  // object with no prototype of its own.
  const prototype = Object.getPrototypeOf(value);
  if (prototype !== null && Object.getPrototypeOf(prototype) !== null) {
    const name = prototype.constructor?.name ?? 'class';
    throw new TypeError(`${at(pointer)} is a ${name} instance, which is no JSON value`);
  }
  for (const key of Object.keys(value)) {
    if (!key.isWellFormed()) {
      throw new RangeError(`${at(pointer)} has a key with a lone surrogate`);
    }
    if (omit && value[key] === undefined) {
      continue;
    }
    const escaped = key.replaceAll('~', '~0').replaceAll('/', '~1');
    check(value[key], `${pointer}/${escaped}`, omit, seen);
  }
}

function at(pointer: string): string {
  return `the value at "${pointer}"`;
}
