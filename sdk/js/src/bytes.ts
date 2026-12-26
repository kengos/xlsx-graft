/** The bytes a caller gives, as the addon takes them. Not exported from the package. */

import { types } from 'node:util';

/**
 * A view of the memory of `data`, which is not copied. Throws a TypeError for
 * `data` that is not a Uint8Array.
 */
export function view(data: Uint8Array): Buffer {
  if (!types.isUint8Array(data)) {
    throw new TypeError('`data` is not a Uint8Array');
  }
  return Buffer.from(data.buffer, data.byteOffset, data.byteLength);
}
