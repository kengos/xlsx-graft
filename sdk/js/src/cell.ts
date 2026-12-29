/** {@link Cell}, which builds tagged cells. */

import { bigintHint } from './cellJson.js';
import * as durationText from './durationText.js';
import * as opJson from './opJson.js';
import * as optionKeys from './optionKeys.js';
import type { TaggedCell } from './writeValues.js';

/** The option every function of {@link Cell} takes; `null` is the same as left out. */
interface Styled {
  style?: string | null | undefined;
}

/** The options of `Cell.formula`; `null` is the same as left out. */
interface FormulaOptions extends Styled {
  result?: string | number | boolean | null | undefined;
  array?: string | null | undefined;
}

const STYLED = ['style'];
const FORMULA = ['result', 'array', 'style'];
const FORMS = "give a text such as '36:15:00', or { milliseconds: v }";

/**
 * Functions that build a tagged cell, for a cell that needs more than a plain
 * value: a text that looks like a number, a formula, a style on a value.
 *
 * Each function returns a new frozen object, with the keys in this order: the
 * tag, then `result` and `array` (only for `formula`), then `style`. An option
 * that is `null` or `undefined` adds no key. The value is not converted
 * (except by `duration`), and the engine checks what it holds.
 *
 * `date`, `time`, `datetime`, `duration` and `error` take the text in the
 * engine's form (`'2026-12-15'`, `'13:45:30.250'`,
 * `'2026-12-15T13:45:30.250'`, `'36:00:00.000'`, `'#N/A'`). A `Date`, a
 * `CalendarDate`, a `TimeOfDay` or a `CellError` is a `CellValue` by itself,
 * which these functions do not take: give it to `cell` or in a row as it is.
 * A date or a time in a cell whose format is not a date number format is shown
 * by Excel, and read by `XlsxReader`, as a number. To write a date in a style
 * whose `numberFormat` is a date format, give the style to `cell`
 * (`book.cell('S', 'A1', date, { style: 'Day' })`). In a row, either declare
 * the style for the column, which takes a `Date` as it is and writes it in the
 * session's time zone (`book.rows('S', [[date]], { columns: [{ style: 'Day' }] })`),
 * or write the text of the date with
 * `Cell.date('2026-12-15', { style: 'Day' })`.
 *
 * The values of a `Row` that was read (`row.values`) are a `WriteRow` as they
 * are. The milliseconds of an elapsed time that `XlsxReader` read can be
 * written with `Cell.duration({ milliseconds: v })`.
 *
 * The functions throw a TypeError for a value that is `undefined`, for a value
 * or an option that is an object, a function, a symbol or a BigInt (except the
 * `{ milliseconds: v }` that `duration` takes), for options that are not a
 * plain object, and for an option they do not have. `duration` also throws one for a
 * number, for an object whose keys are not `milliseconds` alone and for a
 * `milliseconds` that is not a number. They throw a RangeError for NaN, an
 * infinity or a string with a lone surrogate.
 *
 * @example
 * ```ts
 * Cell.string('007'); // { string: '007' }
 * Cell.number(3, { style: 'Head' }); // { number: 3, style: 'Head' }
 * Cell.formula('SUM(B2:B9)', { result: 6 }); // { formula: 'SUM(B2:B9)', result: 6 }
 * Cell.value(null); // { value: null }, an empty cell
 * ```
 */
export const Cell = Object.freeze({
  /** A string cell. */
  string(value: string, options?: Styled | null): Readonly<TaggedCell> {
    return tagged('string', value, options);
  },

  /** A number cell. */
  number(value: number, options?: Styled | null): Readonly<TaggedCell> {
    return tagged('number', value, options);
  },

  /** A boolean cell. */
  bool(value: boolean, options?: Styled | null): Readonly<TaggedCell> {
    return tagged('bool', value, options);
  },

  /** A date from text such as `'2026-12-15'`. */
  date(value: string, options?: Styled | null): Readonly<TaggedCell> {
    return tagged('date', value, options);
  },

  /** A time of day from text such as `'13:45:30.250'`. */
  time(value: string, options?: Styled | null): Readonly<TaggedCell> {
    return tagged('time', value, options);
  },

  /** A date-time from text such as `'2026-12-15T13:45:30.250'`. */
  datetime(value: string, options?: Styled | null): Readonly<TaggedCell> {
    return tagged('datetime', value, options);
  },

  /**
   * An elapsed time, from text such as `'36:15:00'` or from a number of
   * milliseconds, which is truncated toward zero. A number alone is refused,
   * as it does not say its unit.
   */
  duration(
    value: string | { milliseconds: number },
    options?: Styled | null,
  ): Readonly<TaggedCell> {
    return tagged('duration', elapsed(value), options);
  },

  /** An error value from its text, such as `'#N/A'`. */
  error(value: string, options?: Styled | null): Readonly<TaggedCell> {
    return tagged('error', value, options);
  },

  /** A value read by the type of its column; `null` is an empty cell. */
  value(value: string | number | boolean | null, options?: Styled | null): Readonly<TaggedCell> {
    return tagged('value', value, options);
  },

  /**
   * A formula, without the leading `=`. `result` is the value it was last
   * calculated to, and `array` the range an array formula fills.
   */
  formula(text: string, options?: FormulaOptions | null): Readonly<TaggedCell> {
    return tagged('formula', text, options, FORMULA);
  },
});

// The cell `{tag: value}` and the options given, in the order of `keys`.
function tagged(
  tag: string,
  value: unknown,
  options: FormulaOptions | null | undefined,
  keys: readonly string[] = STYLED,
): Readonly<TaggedCell> {
  if (options !== null && options !== undefined) {
    optionKeys.check(options, keys, 'options');
  }
  const cell: Record<string, unknown> = { [tag]: primitive(value, tag, bigintHint) };
  for (const key of keys) {
    const option = options?.[key as keyof FormulaOptions];
    if (option !== null && option !== undefined) {
      cell[key] = primitive(option, key);
    }
  }
  return Object.freeze(cell) as Readonly<TaggedCell>;
}

// `value`, when it is one a member of a tagged cell may have; `key` is where
// it is in the object returned. `forBigint` is what the message for a BigInt
// says to do: only the value of the tag has another way to be written.
function primitive(value: unknown, key: string, forBigint?: string): unknown {
  const pointer = `/${key}`;
  if (value === undefined) {
    // `tagged` leaves out an option that is undefined, so an undefined `value`
    // is the tag's.
    throw new TypeError(`${opJson.at(pointer)} is undefined; an empty cell is null`);
  }
  if (typeof value === 'bigint' && forBigint !== undefined) {
    throw new TypeError(`${opJson.at(pointer)} is a bigint; ${forBigint}`);
  }
  if (value !== null && ['object', 'function', 'symbol', 'bigint'].includes(typeof value)) {
    throw new TypeError(
      `${opJson.at(pointer)} is ${opJson.kind(value)}; the functions of \`Cell\` take null, a ` +
        'string, a number or a boolean',
    );
  }
  opJson.check(value, pointer);
  return value;
}

// The value of the tag `duration` for what `Cell.duration` is given.
function elapsed(value: unknown): unknown {
  if (typeof value === 'number') {
    throw new TypeError(`Cell.duration takes no number, which has no unit; ${FORMS}`);
  }
  if (['bigint', 'symbol', 'function'].includes(typeof value)) {
    throw new TypeError(`Cell.duration takes no ${typeof value}; ${FORMS}`);
  }
  if (typeof value !== 'object' || value === null) {
    return value;
  }
  if (!opJson.isPlainObject(value)) {
    const what = opJson.kind(value).replace(/^an? /, '');
    throw new TypeError(`Cell.duration takes no ${what}; ${FORMS}`);
  }
  if (Object.keys(value).join() !== 'milliseconds' || opJson.symbolKey(value) !== undefined) {
    throw new TypeError(
      `the keys of the object given to Cell.duration are not \`milliseconds\` alone; ${FORMS}`,
    );
  }
  const { milliseconds } = value;
  const pointer = '/duration/milliseconds';
  if (typeof milliseconds !== 'number') {
    throw new TypeError(
      `${opJson.at(pointer)} is ${opJson.kind(milliseconds)}; milliseconds is a number`,
    );
  }
  opJson.check(milliseconds, pointer);
  return durationText.of(milliseconds);
}
