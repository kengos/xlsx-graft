/**
 * The values a caller gives a write session: cells and rows. Each type says
 * what an argument may hold; the engine's reference page `rows-json` says
 * what each key of a tagged cell means.
 */

import type { CalendarDate, CellError, TimeOfDay } from './values.js';

/**
 * A cell written as an object, with one tag at most (`value`, `string`,
 * `number`, `bool`, `date`, `time`, `datetime`, `duration`, `error` or
 * `formula`). `result` and `array` go with `formula`. The keys are sent to
 * the engine as they are. `Cell` builds one.
 */
export interface TaggedCell {
  value?: string | number | boolean | null;
  string?: string;
  number?: number;
  bool?: boolean;
  date?: string;
  time?: string;
  datetime?: string;
  duration?: string;
  error?: string;
  formula?: string;
  result?: string | number | boolean | undefined;
  array?: string | undefined;
  style?: string | undefined;
}

/**
 * The value of one cell; `null` is an empty cell. A `Date` is written as the
 * wall-clock time in the session's time zone. No method takes one in this
 * version, and `rawOp` converts no cell value.
 */
export type CellValue =
  | null
  | string
  | number
  | boolean
  | CalendarDate
  | TimeOfDay
  | Date
  | CellError
  | TaggedCell;

/**
 * One row to write: its cells from column A, or an object that also gives the
 * row's number, from 1, or its height in points. No method takes one in this
 * version, and `rawOp` converts no cell value.
 */
export type WriteRow =
  | readonly CellValue[]
  | {
      row?: number | undefined;
      height?: number | undefined;
      cells: readonly CellValue[];
    };
