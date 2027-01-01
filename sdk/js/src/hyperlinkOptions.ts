/** The options a caller gives `hyperlink`, as the op of the same name takes them. */

/**
 * Where a link goes and what is shown over it. One of `url`, `target` and
 * `definedName` is required, and no more than one; the engine checks that. A
 * key that is `null` or `undefined` is not sent. The keys of `target` are sent
 * as they are. The engine's reference page `write-ops-links` gives the values.
 */
export interface HyperlinkOptions {
  /** The address of a page or a mail address: `http://`, `https://` or `mailto:`. */
  url?: string | null | undefined;
  /** Cells of the workbook: a sheet and, if wanted, a cell or a range of it. */
  target?: { sheet: string; range?: string | undefined } | null | undefined;
  /** A defined name of the workbook or of the sheet of the link. */
  definedName?: string | null | undefined;
  /** What is shown when the pointer is over the link. */
  tooltip?: string | null | undefined;
}

/** The keys {@link HyperlinkOptions} may have. */
export const HYPERLINK_KEYS = ['url', 'target', 'definedName', 'tooltip'];
