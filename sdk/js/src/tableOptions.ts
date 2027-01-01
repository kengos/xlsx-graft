/** The options a caller gives `addTable`, as the op of the same name takes them. */

/**
 * How a table is added. A key that is `null` or `undefined` is not sent. The
 * engine's reference page `write-ops-tables` gives the values.
 */
export interface TableOptions {
  /**
   * The last row of the table, at least the row below the header row. Without it
   * the table ends at the last row the sheet has when the workbook is saved,
   * whatever its columns, and at least at the row below the header.
   */
  lastRow?: number | null | undefined;
  /** A table style built into Excel; `'none'` is no style, left out is `TableStyleMedium2`. */
  tableStyle?: string | null | undefined;
  /** `false` leaves the filter buttons off the header cells. */
  filterButtons?: boolean | null | undefined;
}

/** The keys {@link TableOptions} may have. */
export const TABLE_KEYS = ['lastRow', 'tableStyle', 'filterButtons'];
