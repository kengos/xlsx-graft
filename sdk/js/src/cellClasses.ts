/**
 * The classes of the cell values that JavaScript has no type for.
 *
 * It has one for an instant (`Date`) but none for a date alone or a time of
 * day on the lines this package supports: a `Date` would put a date-only cell
 * at a midnight, and a time of day on a date, that the workbook never gave.
 */

import { kind } from './opJson.js';

/** A date with no time and no zone, as a date cell holds it. */
export class CalendarDate {
  readonly year: number;
  /** From 1, January. */
  readonly month: number;
  readonly day: number;

  /**
   * Throws a TypeError for a part that is not a number, and a RangeError for a
   * date the Gregorian calendar, extended to the years 1 to 9999, does not have.
   * The first date a workbook can hold depends on the workbook, and is checked
   * when the date is written.
   */
  constructor(year: number, month: number, day: number) {
    this.year = whole('year', year, 1, 9999);
    this.month = whole('month', month, 1, 12);
    const last = daysOf(year, month);
    this.day = whole('day', day, 1, last, () => ` (${pad(year, 4)}-${pad(month, 2)})`);
    Object.freeze(this);
  }

  /** `2024-01-31`. */
  toString(): string {
    return `${pad(this.year, 4)}-${pad(this.month, 2)}-${pad(this.day, 2)}`;
  }
}

/** A time of day with no date and no zone, as a time cell holds it. */
export class TimeOfDay {
  readonly hour: number;
  readonly minute: number;
  readonly second: number;
  readonly millisecond: number;

  /**
   * Throws a TypeError for a part that is not a number, and a RangeError for one
   * that is not a whole number from 0 to 23 (the hour), 59 (the minute and the
   * second) or 999 (the millisecond).
   */
  constructor(hour: number, minute: number, second: number, millisecond: number) {
    this.hour = whole('hour', hour, 0, 23);
    this.minute = whole('minute', minute, 0, 59);
    this.second = whole('second', second, 0, 59);
    this.millisecond = whole('millisecond', millisecond, 0, 999);
    Object.freeze(this);
  }

  /** `18:00:00.000`. */
  toString(): string {
    const { hour, minute, second, millisecond } = this;
    return `${pad(hour, 2)}:${pad(minute, 2)}:${pad(second, 2)}.${pad(millisecond, 3)}`;
  }
}

/**
 * An error value, such as `#N/A`. Never a string: a cell holding the text
 * `#N/A` would be one too.
 */
export class CellError {
  readonly text: string;

  /** Takes any string, and throws a TypeError for any other value. */
  constructor(text: string) {
    if (typeof text !== 'string') {
      throw new TypeError(`\`text\` is ${kind(text)}, not a string`);
    }
    this.text = text;
    Object.freeze(this);
  }

  toString(): string {
    return this.text;
  }
}

// `value`, the part `name`, checked. `where` says more after the range.
function whole(
  name: string,
  value: number,
  least: number,
  most: number,
  where: () => string = () => '',
): number {
  if (typeof value !== 'number') {
    throw new TypeError(`\`${name}\` is ${kind(value)}, not a number`);
  }
  if (!(Number.isInteger(value) && value >= least && value <= most)) {
    throw new RangeError(
      `\`${name}\` is ${value}, not a whole number from ${least} to ${most}${where()}`,
    );
  }
  return value;
}

function daysOf(year: number, month: number): number {
  if (month === 2) {
    const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
    return leap ? 29 : 28;
  }
  return [4, 6, 9, 11].includes(month) ? 30 : 31;
}

function pad(n: number, width: number): string {
  return String(n).padStart(width, '0');
}
