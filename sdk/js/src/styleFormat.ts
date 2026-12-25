/** The format a caller gives `style`, as the op of the same name takes it. */

type Color = string | { theme: number; tint?: number | undefined };

type Underline = 'none' | 'single' | 'double' | 'singleAccounting' | 'doubleAccounting';

type VerticalAlign = 'baseline' | 'superscript' | 'subscript';

type Pattern =
  | 'none'
  | 'solid'
  | 'mediumGray'
  | 'darkGray'
  | 'lightGray'
  | 'darkHorizontal'
  | 'darkVertical'
  | 'darkDown'
  | 'darkUp'
  | 'darkGrid'
  | 'darkTrellis'
  | 'lightHorizontal'
  | 'lightVertical'
  | 'lightDown'
  | 'lightUp'
  | 'lightGrid'
  | 'lightTrellis'
  | 'gray125'
  | 'gray0625';

type EdgeStyle =
  | 'none'
  | 'thin'
  | 'medium'
  | 'dashed'
  | 'dotted'
  | 'thick'
  | 'double'
  | 'hair'
  | 'mediumDashed'
  | 'dashDot'
  | 'mediumDashDot'
  | 'dashDotDot'
  | 'mediumDashDotDot'
  | 'slantDashDot';

interface Edge {
  style: EdgeStyle;
  color?: Color | undefined;
}

interface Font {
  name?: string | undefined;
  size?: number | undefined;
  bold?: boolean | undefined;
  italic?: boolean | undefined;
  strike?: boolean | undefined;
  underline?: Underline | undefined;
  color?: Color | undefined;
  verticalAlign?: VerticalAlign | undefined;
}

interface Fill {
  pattern: Pattern;
  foreground?: Color | undefined;
  background?: Color | undefined;
}

interface Border {
  left?: Edge | undefined;
  right?: Edge | undefined;
  top?: Edge | undefined;
  bottom?: Edge | undefined;
  diagonal?: Edge | undefined;
  diagonalUp?: boolean | undefined;
  diagonalDown?: boolean | undefined;
}

interface Alignment {
  horizontal?:
    | 'general'
    | 'left'
    | 'center'
    | 'right'
    | 'fill'
    | 'justify'
    | 'centerContinuous'
    | 'distributed'
    | undefined;
  vertical?: 'top' | 'center' | 'bottom' | 'justify' | 'distributed' | undefined;
  wrapText?: boolean | undefined;
  shrinkToFit?: boolean | undefined;
  indent?: number | undefined;
  textRotation?: number | undefined;
}

interface Protection {
  locked?: boolean | undefined;
  hidden?: boolean | undefined;
}

/**
 * The cell format of a style. What a group states (such as `bold` of `font`)
 * replaces the same thing in the format of a cell, and what it leaves out
 * stays. A `fill`, and each edge of a `border`, is replaced as a whole. A group
 * that is `null` or `undefined` is not sent. The keys inside a group are sent
 * as they are.
 *
 * A color is `'#RRGGBB'` or a color of the workbook's theme, `{ theme, tint }`.
 * The engine's reference page `write-ops-workbook` gives the range of each
 * value.
 *
 * @example
 * ```ts
 * const head = {
 *   font: { bold: true },
 *   fill: { pattern: 'solid', foreground: '#FFFF00' },
 * } satisfies StyleFormat;
 * book.style('Head', head);
 * ```
 */
export interface StyleFormat {
  font?: Font | null | undefined;
  fill?: Fill | null | undefined;
  border?: Border | null | undefined;
  /** A number format code, such as `'#,##0'`. */
  numberFormat?: string | null | undefined;
  alignment?: Alignment | null | undefined;
  protection?: Protection | null | undefined;
}

/** The keys a {@link StyleFormat} may have. */
export const STYLE_KEYS = ['font', 'fill', 'border', 'numberFormat', 'alignment', 'protection'];
