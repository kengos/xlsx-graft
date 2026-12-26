/** Objects and arrays whose properties do not behave as those of a literal do. */

/** `target` with the property `key`, which `Object.keys` does not list. */
export function withHidden<T extends object>(target: T, key: string, value: unknown): T {
  return Object.defineProperty(target, key, { value, enumerable: false });
}

class List extends Array<unknown> {
  toJSON(): unknown {
    return 1;
  }
}

/**
 * The description for the test name of a plain object or an array that holds
 * `item`, and that object or array. JSON.stringify writes each as `1`.
 */
export function writtenAsOne(item: unknown): [string, unknown][] {
  return [
    ['an object', withHidden({ item }, 'toJSON', () => 1)],
    ['an array', withHidden([item], 'toJSON', () => 1)],
    ['an array of a class derived from Array', List.of(item)],
  ];
}

/** An object whose one key is `key`, and how many times the value of that key was read. */
export function counting(key: string, value: unknown): { object: object; reads: () => number } {
  let reads = 0;
  const object = Object.defineProperty({}, key, {
    enumerable: true,
    get: () => {
      reads += 1;
      return value;
    },
  });
  return { object, reads: () => reads };
}
