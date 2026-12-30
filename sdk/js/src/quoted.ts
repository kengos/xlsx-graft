/**
 * How a message quotes text this package did not write: on one line, without
 * control characters, and no longer than {@link LIMIT}. Not exported from the
 * package.
 */

/** How much of a text a message quotes, in code points. */
const LIMIT = 200;

// The general category C (control, format, private-use, unassigned and a lone
// surrogate) and the line and paragraph separators.
const HIDDEN = /[\p{C}\p{Zl}\p{Zp}]+/gu;

// The first LIMIT code points of a line that has more.
const HEAD = new RegExp(`^.{${LIMIT}}(?=.)`, 'su');

/**
 * `text` with each run of hidden characters as one space, then its start and
 * `...` when that is longer than the limit. The cut is never through a code
 * point.
 */
export function of(text: string): string {
  const line = text.replace(HIDDEN, ' ');
  const head = HEAD.exec(line);
  return head === null ? line : `${head[0]}...`;
}
