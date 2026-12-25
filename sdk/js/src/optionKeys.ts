/** Refuses the keys of an options object that are not options. Not exported from the package. */

/**
 * Checks that `given` is an object whose every key is one of `allowed`. Throws
 * a TypeError when it is not. `what` names the object in the message, and
 * `hint` adds to the message for a key that is refused. Keys of the prototype
 * are checked too, as the options are read from the prototype as well.
 */
export function check(
  given: unknown,
  allowed: readonly string[],
  what: string,
  hint: (key: string) => string = () => '',
): void {
  if (typeof given !== 'object' || given === null || Array.isArray(given)) {
    throw new TypeError(`\`${what}\` is not an object`);
  }
  for (const key in given) {
    if (!allowed.includes(key)) {
      throw new TypeError(`\`${what}\` has no key \`${key}\`${hint(key)}`);
    }
  }
}
