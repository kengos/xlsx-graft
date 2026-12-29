/** The instant of a `Date` a caller gave. Not exported from the package. */

/**
 * The time value of `date`, in ms from the epoch, NaN for an invalid Date. It is
 * read from the Date itself: no method of `date` is called, so a class derived
 * from Date that has a `getTime` or a `toISOString` of its own gives the instant
 * it holds. What checks or writes a date takes this number, never the `Date`.
 */
export function of(date: Date): number {
  return Date.prototype.getTime.call(date);
}
