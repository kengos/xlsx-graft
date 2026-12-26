/** The name of the file a caller gives. Not exported from the package. */

import { fileURLToPath } from 'node:url';

/** The name `path`, a path or a `file:` URL, gives. Throws a TypeError for any other URL. */
export function of(path: string | URL): string {
  return typeof path === 'string' ? path : fileURLToPath(path);
}
