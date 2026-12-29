/** Objects and arrays whose properties do not behave as those of a literal do. */

import { types } from 'node:util';
import { constants, runInThisContext } from 'node:vm';

/** `target` with the property `key`, which `Object.keys` does not list. */
export function withHidden<T extends object>(target: T, key: string, value: unknown): T {
  return Object.defineProperty(target, key, { value, enumerable: false, configurable: true });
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

/**
 * An object whose prototype holds `inherited` and has no prototype of its own;
 * `own` is what the object holds itself.
 */
export function inheriting(inherited: object, own: object = {}): object {
  const prototype = Object.defineProperties(
    Object.create(null),
    Object.getOwnPropertyDescriptors(inherited),
  );
  return Object.assign(Object.create(prototype), own);
}

/**
 * What `call` returns while no property of `Object.prototype` can be assigned,
 * as when the caller froze it; it is as before after the call.
 */
export function withReadOnlyPrototype<T>(call: () => T): T {
  const writable = Object.entries(Object.getOwnPropertyDescriptors(Object.prototype))
    .filter(([, descriptor]) => descriptor.writable)
    .map(([key]) => key);
  const set = (value: boolean) => {
    for (const key of writable) {
      Object.defineProperty(Object.prototype, key, { writable: value });
    }
  };
  set(false);
  try {
    return call();
  } finally {
    set(true);
  }
}

/** What `JSON.rawJSON(text)` returns. */
export function rawJson(text: string): object {
  return (JSON as unknown as { rawJSON(text: string): object }).rawJSON(text);
}

/** The namespace of an ES module that Node.js loaded, whose one export is `maxEntries`. */
export async function moduleNamespace(maxEntries: number): Promise<object> {
  const url = `data:text/javascript,export const maxEntries = ${maxEntries}`;
  // Vitest replaces an import() of this file by a function of its own.
  const namespace: object = await runInThisContext(`import(${JSON.stringify(url)})`, {
    importModuleDynamically: constants.USE_MAIN_CONTEXT_DEFAULT_LOADER,
  });
  if (!types.isModuleNamespaceObject(namespace)) {
    throw new Error('the import gave no module namespace');
  }
  return namespace;
}

/** The object some bundlers write for a module: a hidden tag, and a getter for each export. */
export function bundled(values: Record<string, unknown>, esModule = false): object {
  const module = Object.defineProperty({}, Symbol.toStringTag, { value: 'Module' });
  if (esModule) {
    Object.defineProperty(module, '__esModule', { value: true });
  }
  for (const [key, value] of Object.entries(values)) {
    Object.defineProperty(module, key, { enumerable: true, get: () => value });
  }
  return module;
}

/** An object holding `values` made by a constructor whose prototype is empty. */
export function dictionary(values: object): object {
  function Empty(): void {}
  Empty.prototype = Object.create(null);
  return Object.assign(Reflect.construct(Empty, []), values);
}

/** An object holding `values` that is an instance of a class that extends `null`. */
export function extendingNull(values: object): object {
  class Bare extends (null as unknown as ObjectConstructor) {
    static make(): object {
      return Object.create(Bare.prototype);
    }
  }
  return Object.assign(Bare.make(), values);
}
