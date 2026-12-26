/** The name of the file a caller gives. Not exported from the package. */

import { fileURLToPath } from 'node:url';
import * as opJson from './opJson.js';

/**
 * The name `path`, a path or a `file:` URL, gives; `argument` is what the
 * caller knows `path` as.
 *
 * Throws a TypeError that names `argument` for a `path` that is neither, and for
 * a URL `fileURLToPath` makes no path of, such as one that is not a `file:` URL,
 * one with `%2F` or one with a `%` that is not the escape of UTF-8 text; which
 * others there are depends on the operating system.
 */
export function of(path: string | URL, argument: string): string {
  if (typeof path === 'string') {
    return path;
  }
  try {
    return fileURLToPath(path);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ERR_INVALID_ARG_TYPE') {
      throw new TypeError(
        `\`${argument}\` is ${opJson.kind(path)}, not a string or a \`file:\` URL`,
      );
    }
    throw new TypeError(
      `\`${argument}\` is a URL that Node.js makes no path of (${error}): ` +
        'make the URL of a file with `pathToFileURL` of `node:url`',
      { cause: error },
    );
  }
}
