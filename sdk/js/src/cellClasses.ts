/**
 * The classes of the cell values that JavaScript has no type for.
 *
 * It has one for an instant (`Date`) but none for a date alone or a time of
 * day on the lines this package supports: a `Date` would put a date-only cell
 * at a midnight, and a time of day on a date, that the workbook never gave.
 */

/** A date with no time and no zone, as a date cell holds it. */
export class CalendarDate {
  readonly year: number;
  /** From 1, January. */
  readonly month: number;
  readonly day: number;

  constructor(year: number, month: number, day: number) {
    this.year = year;
    this.month = month;
    this.day = day;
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

  constructor(hour: number, minute: number, second: number, millisecond: number) {
    this.hour = hour;
    this.minute = minute;
    this.second = second;
    this.millisecond = millisecond;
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

  constructor(text: string) {
    this.text = text;
    Object.freeze(this);
  }

  toString(): string {
    return this.text;
  }
}

function pad(n: number, width: number): string {
  return String(n).padStart(width, '0');
}
