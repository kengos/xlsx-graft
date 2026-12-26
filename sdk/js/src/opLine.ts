/** The line of an op, from its keys and the options that are given. Not exported from the package. */

import * as opJson from './opJson.js';

/**
 * The op `op` as one line of JSON, with the keys `op`, those of `required` and
 * those of `given`, in that order. A key of both is written once, with the value
 * of `given`.
 *
 * Throws as {@link opJson.line} does for a value of `required`, and as
 * {@link opJson.omitting} does for a value of `given`: an object inside it
 * may have a key that is `undefined`, which is left out.
 */
export function text(
  op: string,
  required: Readonly<Record<string, unknown>>,
  given: Readonly<Record<string, unknown>> = {},
): string {
  const written = opJson.copy(required, '') as Record<string, unknown>;
  for (const [key, value] of Object.entries(given)) {
    written[key] = opJson.copy(value, `/${key}`, 'any');
  }
  return JSON.stringify({ op, ...written });
}
