/** The bytes a caller gives, as the addon takes them. Not exported from the package. */

/** A view of the memory of `data`, which is not copied. */
export function view(data: Uint8Array): Buffer {
  return Buffer.from(data.buffer, data.byteOffset, data.byteLength);
}
