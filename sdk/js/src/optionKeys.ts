/**
 * Refuses an object of named values that has a key it does not take, or, for
 * options, that is not a plain object. Not exported from the package.
 */

import * as opJson from './opJson.js';
import * as quoted from './quoted.js';

/**
 * Checks that `given` is a plain object whose every enumerable key is one of
 * `allowed`. Throws a TypeError when it is not. `what` names the object in the
 * message, and `hint` adds to the message for a string key that is refused.
 *
 * The keys an object inherits are looked at too: one that is no option is
 * named in the message before the object is refused for not being plain.
 */
export function check(
  given: unknown,
  allowed: readonly string[],
  what: string,
  hint?: (key: string) => string,
): void {
  if (typeof given !== 'object' || given === null || Array.isArray(given)) {
    throw new TypeError(`\`${what}\` is not an object`);
  }
  checkKeys(given, allowed, what, hint);
  // An instance of a class, such as a Map, can have no key of its own and be
  // taken as no options at all.
  if (!opJson.isPlainObject(given)) {
    throw new TypeError(`\`${what}\` is ${opJson.kind(given)}, not a plain object`);
  }
}

/**
 * Checks that every enumerable key of `given` is one of `allowed`: its own,
 * symbols too, and the string keys it inherits. Throws a TypeError when one is
 * not, with `what` and `hint` as for {@link check}. Whether `given` is a plain
 * object is not looked at.
 */
export function checkKeys(
  given: object,
  allowed: readonly string[],
  what: string,
  hint: (key: string) => string = () => '',
): void {
  for (const key in given) {
    if (!allowed.includes(key)) {
      throw new TypeError(`\`${what}\` has no key \`${quoted.of(key)}\`${hint(key)}`);
    }
  }
  const symbol = opJson.symbolKey(given);
  if (symbol !== undefined) {
    throw new TypeError(`\`${what}\` has no key ${quoted.of(String(symbol))}`);
  }
}

/**
 * The keys of `object` that have a value: a new object with the keys of
 * `allowed` whose value is neither `null` nor `undefined`, in the order of
 * `allowed`. Each is read once, by its name.
 *
 * Throws as {@link check} does, `what` naming `object` in the message.
 */
export function given(
  object: unknown,
  allowed: readonly string[],
  what: string,
): Record<string, unknown> {
  check(object, allowed, what);
  const values: Record<string, unknown> = {};
  for (const key of allowed) {
    const value = (object as Record<string, unknown>)[key];
    if (value !== null && value !== undefined) {
      values[key] = value;
    }
  }
  return values;
}

/**
 * The options of an op method that are {@link given}. `options` that are `null`
 * or `undefined` give none.
 *
 * Throws as {@link check} does.
 */
export function read(options: unknown, allowed: readonly string[]): Record<string, unknown> {
  return options === null || options === undefined ? {} : given(options, allowed, 'options');
}
