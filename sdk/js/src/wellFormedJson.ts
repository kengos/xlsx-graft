/**
 * The JSON the package sends to the engine for a value of the caller's, with
 * every lone surrogate replaced. Not exported from the package.
 */

/**
 * `value` as JSON, a lone surrogate in a string (a key included) written as
 * U+FFFD. Written as the escape JSON.stringify makes of it (`\ud800`), the
 * engine's JSON parser refuses it, and a refusal of the options is the
 * engine's INVALID_ARG, which is a bug of this package, not of the caller. As
 * U+FFFD the string is checked by the engine as any other.
 *
 * Throws a TypeError for a value JSON cannot write (a BigInt, a cycle).
 */
export function call(value: unknown): string {
  return JSON.stringify(value, wellFormed());
}

// A JSON.stringify replacer. An object whose keys are all well-formed is
// returned as it is. One with a lone surrogate in a key is replaced by a copy;
// the copy is made once for each object of one stringify (`copies`), so that
// an object that refers to itself is still found by JSON.stringify and throws
// its TypeError.
function wellFormed(): (key: string, value: unknown) => unknown {
  const copies = new WeakMap<object, object>();
  return (_key, value) => {
    if (typeof value === 'string') {
      return value.toWellFormed();
    }
    if (typeof value !== 'object' || value === null || Array.isArray(value)) {
      return value;
    }
    const entries = Object.entries(value);
    if (entries.every(([key]) => key.isWellFormed())) {
      return value;
    }
    let copy = copies.get(value);
    if (copy === undefined) {
      copy = Object.fromEntries(entries.map(([key, item]) => [key.toWellFormed(), item]));
      copies.set(value, copy);
    }
    return copy;
  };
}
