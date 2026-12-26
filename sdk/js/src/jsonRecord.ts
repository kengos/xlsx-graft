/**
 * Reads the JSON the engine gives, an object at a time: each function takes the
 * value of one key and throws a TypeError, which names the key, for a value
 * that is not what it reads. Not exported from the package.
 */

/**
 * The object that `json` is. Throws a SyntaxError for text that is not JSON, and
 * a TypeError for an array, null or a scalar.
 */
export function parse(json: string): Record<string, unknown> {
  const value: unknown = JSON.parse(json);
  if (!isObject(value)) {
    throw new TypeError(`${JSON.stringify(value)} is not an object`);
  }
  return value;
}

/** The value of `key`, which `record` must have. Throws a TypeError otherwise. */
export function field(record: Record<string, unknown>, key: string): unknown {
  if (!Object.hasOwn(record, key)) {
    throw new TypeError(`no \`${key}\``);
  }
  return record[key];
}

/** The array at `key`, whose elements are not looked at. */
function array(record: Record<string, unknown>, key: string): unknown[] {
  const value = field(record, key);
  if (!Array.isArray(value)) {
    throw new TypeError(`\`${key}\` is not an array`);
  }
  return value;
}

/** The array of objects at `key`. Throws a TypeError for a value that is not one. */
export function list(record: Record<string, unknown>, key: string): Record<string, unknown>[] {
  const values = array(record, key);
  if (!values.every(isObject)) {
    throw new TypeError(`\`${key}\` has an element that is not an object`);
  }
  return values;
}

/** The array of strings at `key`. Throws a TypeError for a value that is not one. */
export function texts(record: Record<string, unknown>, key: string): string[] {
  const values = array(record, key);
  if (!values.every((value) => typeof value === 'string')) {
    throw new TypeError(`\`${key}\` has an element that is not a string`);
  }
  return values;
}

/** The string at `key`. Throws a TypeError for a value that is not a string. */
export function text(record: Record<string, unknown>, key: string): string {
  const value = field(record, key);
  if (typeof value !== 'string') {
    throw new TypeError(`\`${key}\` is not a string`);
  }
  return value;
}

/** The number at `key`. Throws a TypeError for a value that is not a number. */
export function number(record: Record<string, unknown>, key: string): number {
  const value = field(record, key);
  if (typeof value !== 'number') {
    throw new TypeError(`\`${key}\` is not a number`);
  }
  return value;
}

/** The boolean at `key`. Throws a TypeError for a value that is not a boolean. */
export function bool(record: Record<string, unknown>, key: string): boolean {
  const value = field(record, key);
  if (typeof value !== 'boolean') {
    throw new TypeError(`\`${key}\` is not a boolean`);
  }
  return value;
}

/** The object at `key`. Throws a TypeError for an array, null or a scalar. */
export function object(record: Record<string, unknown>, key: string): Record<string, unknown> {
  const value = field(record, key);
  if (!isObject(value)) {
    throw new TypeError(`\`${key}\` is not an object`);
  }
  return value;
}

/** Reads the value of a key, as {@link text}, {@link number}, {@link bool} and {@link object} do. */
type Read<T> = (record: Record<string, unknown>, key: string) => T;

/** What `read` gives for `key`, or the null there. Throws as `read` does otherwise. */
export function orNull<T>(record: Record<string, unknown>, key: string, read: Read<T>): T | null {
  return field(record, key) === null ? null : read(record, key);
}

/**
 * What `read` gives for `key`, a key the engine may leave out; undefined when
 * `record` does not have it. Throws as `read` does otherwise.
 */
export function optional<T>(
  record: Record<string, unknown>,
  key: string,
  read: Read<T>,
): T | undefined {
  return Object.hasOwn(record, key) ? read(record, key) : undefined;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
