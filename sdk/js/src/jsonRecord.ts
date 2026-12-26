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

/**
 * The value of `key`, taken to be of the type the caller needs. Throws a
 * TypeError when `record` does not have the key.
 */
export function get<T>(record: Record<string, unknown>, key: string): T {
  return field(record, key) as T;
}

/**
 * The array at `key`; what it holds is not looked at. Throws a TypeError for a
 * value that is not an array.
 */
export function array(record: Record<string, unknown>, key: string): unknown[] {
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

/** The string at `key`. Throws a TypeError for a value that is not a string. */
export function text(record: Record<string, unknown>, key: string): string {
  const value = field(record, key);
  if (typeof value !== 'string') {
    throw new TypeError(`\`${key}\` is not a string`);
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

/** The object or the null at `key`. Throws a TypeError for an array or a scalar. */
export function nullable(
  record: Record<string, unknown>,
  key: string,
): Record<string, unknown> | null {
  return field(record, key) === null ? null : object(record, key);
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
