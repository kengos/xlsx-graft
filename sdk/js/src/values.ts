/** What a read hands over: rows, their values and the sheets of a book. */

import type { CalendarDate, CellError, TimeOfDay } from './cellClasses.js';

/**
 * One cell's value:
 *
 * | Cell     | Value                                                 |
 * | -------- | ----------------------------------------------------- |
 * | empty    | `null`                                                |
 * | string   | `string`                                              |
 * | number   | `number`                                              |
 * | boolean  | `boolean`                                             |
 * | date     | {@link CalendarDate}                                  |
 * | time     | {@link TimeOfDay}                                     |
 * | datetime | `Date`, the wall-clock time in the caller's zone      |
 * | elapsed  | `number` of milliseconds, not wrapped at a day        |
 * | error    | {@link CellError}                                     |
 */
export type Value = null | string | number | boolean | CalendarDate | TimeOfDay | Date | CellError;

/** One row a sheet writes: its number from 1, and its values from column A. */
export class Row {
  readonly number: number;
  readonly values: readonly Value[];

  constructor(number: number, values: readonly Value[]) {
    this.number = number;
    this.values = Object.freeze([...values]);
    Object.freeze(this);
  }
}

/** What a sheet holds: a `chartsheet` holds no cells to read. */
export type SheetKind = 'worksheet' | 'chartsheet' | 'dialogsheet' | 'macrosheet' | 'unknown';

/** Whether a sheet is shown. */
export type SheetState = 'visible' | 'hidden' | 'veryHidden' | 'unknown';

/** One sheet of a book, as the workbook lists it. */
export class SheetInfo {
  /** From 0, every sheet counted: what `book.sheet(index)` takes. */
  readonly index: number;
  readonly name: string;
  readonly kind: SheetKind;
  readonly state: SheetState;

  constructor(index: number, name: string, kind: SheetKind, state: SheetState) {
    this.index = index;
    this.name = name;
    this.kind = kind;
    this.state = state;
    Object.freeze(this);
  }
}

// What an addon newer than the package may name otherwise is `unknown`.
const KINDS: readonly SheetKind[] = ['worksheet', 'chartsheet', 'dialogsheet', 'macrosheet'];
const STATES: readonly SheetState[] = ['visible', 'hidden', 'veryHidden'];

/** The {@link SheetKind} the engine names with `name`; `unknown` for a name this package lacks. */
export function sheetKind(name: string): SheetKind {
  return KINDS.find((kind) => kind === name) ?? 'unknown';
}

/** The {@link SheetState} the engine names with `name`; `unknown` for a name this package lacks. */
export function sheetState(name: string): SheetState {
  return STATES.find((state) => state === name) ?? 'unknown';
}
