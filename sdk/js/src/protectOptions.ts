/** The options a caller gives `protectSheet`, as the op of the same name takes them. */

interface Allow {
  selectLockedCells?: boolean | undefined;
  selectUnlockedCells?: boolean | undefined;
  formatCells?: boolean | undefined;
  formatColumns?: boolean | undefined;
  formatRows?: boolean | undefined;
  insertColumns?: boolean | undefined;
  insertRows?: boolean | undefined;
  insertHyperlinks?: boolean | undefined;
  deleteColumns?: boolean | undefined;
  deleteRows?: boolean | undefined;
  sort?: boolean | undefined;
  autoFilter?: boolean | undefined;
  pivotTables?: boolean | undefined;
  editObjects?: boolean | undefined;
  editScenarios?: boolean | undefined;
}

/**
 * How a sheet is protected. A key that is `null` or `undefined` is not sent.
 * The keys of `allow` are sent as they are. The engine's reference page
 * `write-ops-content` gives the range of each value and what is allowed when
 * a key of `allow` is left out.
 */
export interface ProtectOptions {
  /** The workbook stores its hash. Without it the sheet is protected with no password. */
  password?: string | null | undefined;
  /** 16 bytes in base64, only with `password`; random when left out. */
  salt?: string | null | undefined;
  /** Only with `password`. */
  spinCount?: number | null | undefined;
  /** What the protected sheet allows. */
  allow?: Allow | null | undefined;
}

/** The keys {@link ProtectOptions} may have. */
export const PROTECT_KEYS = ['password', 'salt', 'spinCount', 'allow'];
