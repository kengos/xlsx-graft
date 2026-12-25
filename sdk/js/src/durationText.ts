/** An elapsed time as the engine reads it. Not exported from the package. */

/**
 * `milliseconds`, a finite number, as `h:mm:ss.sss`, truncated toward zero.
 * The hours are not wrapped at a day. A value that is still negative after the
 * truncation starts with `-`, which the engine refuses.
 */
export function of(milliseconds: number): string {
  // A BigInt, so that a large number of hours is not written with an exponent.
  const whole = BigInt(Math.trunc(milliseconds));
  const size = whole < 0n ? -whole : whole;
  const sign = whole < 0n ? '-' : '';
  const minutes = pad((size / 60_000n) % 60n, 2);
  const seconds = pad((size / 1000n) % 60n, 2);
  return `${sign}${size / 3_600_000n}:${minutes}:${seconds}.${pad(size % 1000n, 3)}`;
}

function pad(n: bigint, width: number): string {
  return String(n).padStart(width, '0');
}
