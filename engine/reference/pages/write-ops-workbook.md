---
title: Write ops for the sheets, defined names and styles of a workbook
summary: The write ops that change the sheets of the workbook, its defined names and the styles a session declares - addSheet, renameSheet, deleteSheet, moveSheet, setSheetState, activateSheet, setDefinedName, removeDefinedName and style.
tools: []
---

# Write ops for the sheets, defined names and styles of a workbook

These ops change the workbook as a whole and not the content of one sheet. Which ops there are, and the session they apply to, is in the table of `write-ops`; the ops that write the content of a sheet are in `write-ops-content`. Positions are counted from 1. A sheet is named as the workbook names it, letter case aside. A sheet the session adds is written with the ops of `write-ops-content`, and the sheets of the result (`sheets`) list the sheets the workbook has.

In a created workbook, the first `addSheet` replaces the built-in sheet and may give no position but 1.

## addSheet

Adds a sheet.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `addSheet` |
| `name` | string, required | The sheet's name |
| `position` | integer | Where the sheet goes, counted from 1. Last when left out |

- Faults: `required` (hint `name`), `wrong_type`, `unknown_key`, and the refusals `position_from_one` (the position is 0), `position_out_of_range` (past the end; `args.max` is the number of sheets plus 1), `sheet_name_invalid` (the hint is the first rule the name breaks: `empty`, `too_long`, `character`, `apostrophe`, `control` or `reserved`), `sheet_name_taken` (the hint is the other sheet's name) and `sheet_id_exhausted`.

## renameSheet

Gives a sheet a new name. What the sheet holds is kept.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `renameSheet` |
| `sheet` | string, required | The sheet to rename |
| `name` | string, required | The new name |

- Faults: `required`, `wrong_type`, `unknown_key`, and the refusals `sheet_missing`, `sheet_name_invalid`, `sheet_name_taken`. In a created workbook with no sheet, `no_sheet_added`.

## deleteSheet

Deletes a sheet.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `deleteSheet` |
| `sheet` | string, required | The sheet to delete |

- Faults: `required`, `wrong_type`, `unknown_key`, and the refusals `sheet_missing`, `last_sheet` (the workbook's only sheet) and `last_visible_sheet` (the workbook would have no visible sheet).

## moveSheet

Moves a sheet to a position.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `moveSheet` |
| `sheet` | string, required | The sheet to move |
| `position` | integer, required | The new position, counted from 1 |

- Faults: `required`, `wrong_type` (a number with a fraction or a negative one is not an integer of 0 or more), `unknown_key`, and the refusals `sheet_missing`, `position_from_one` and `position_out_of_range` (`args.max` is the number of sheets).

## setSheetState

Makes a sheet visible, hidden or very hidden.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `setSheetState` |
| `sheet` | string, required | The sheet |
| `state` | string, required | `visible`, `hidden` or `veryHidden` |

- Faults: `required`, `wrong_type`, `unknown_key`, `unknown_value` (the pointer is `/state`; the hint is the spelling it is likely meant to be, such as `veryHidden` for `very_hidden`), and the refusals `sheet_missing` and `last_visible_sheet` (the pointer is `/state`).

## activateSheet

Makes a sheet the active sheet.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `activateSheet` |
| `sheet` | string, required | The sheet |

- Faults: `required`, `wrong_type`, `unknown_key`, and the refusals `sheet_missing` and `sheet_hidden` (the sheet is hidden or very hidden).

## setDefinedName

Sets a defined name to a formula, replacing the one of the same name and scope. When no definition of the scope has the name, letter case aside, the op adds a new one. Before you change a name of an opened workbook, take its exact name and scope from the CLI's `xlsx-graft defined-names FILE --format json`. A few listed names are not matched, and the op then adds a second definition or is refused: see the section "Names a write op does not match" of the page `defined-names` (`xlsx-graft://reference/defined-names`), and list the names again after you write.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `setDefinedName` |
| `name` | string, required | The defined name |
| `formula` | string, required | The formula, written without a leading `=`. Any length up to the most bytes a line may take |
| `scope` | string | The sheet the name is scoped to. The workbook when left out |

- Faults: `required`, `wrong_type`, `unknown_key`, and the refusals `defined_name_invalid` (the hint is the first rule the name breaks: `character`, `xml`, `too_long`, `reference`, `boolean`, `reserved_prefix` or `builtin_scope`), `defined_name_table` (a table has that name), `defined_names_too_many`, `formula_malformed`, `formula_sheet_missing` (the hint is the sheet's name as the formula writes it) and `sheet_missing` (the pointer is `/scope`).

## removeDefinedName

Removes a defined name. Take the exact name and scope from the CLI's `xlsx-graft defined-names FILE --format json`. A few listed names are not matched: see the section "Names a write op does not match" of the page `defined-names` (`xlsx-graft://reference/defined-names`).

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `removeDefinedName` |
| `name` | string, required | The defined name |
| `scope` | string | The sheet the name is scoped to. The workbook when left out |

- Faults: `required`, `wrong_type`, `unknown_key`, and the refusals `defined_name_missing` and `sheet_missing`.

## style

Declares a style under a name. Declaring a style changes nothing in the workbook: the style is added to the styles part when the first `rows` or `cell` op uses it, as a cell format. It is allowed before the first `addSheet` of a created workbook.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `style` |
| `name` | string, required | The name, one or more characters, compared as written. Declared once |
| `font` | object | `name` (not empty, characters XML 1.0 can hold), `size` (1 to 409), `bold`, `italic`, `strike` (booleans), `underline` (`none`, `single`, `double`, `singleAccounting` or `doubleAccounting`), `color` (a color) and `verticalAlign` (`baseline`, `superscript` or `subscript`) |
| `fill` | object | A pattern fill: `pattern` (required) and the colors `foreground` and `background`. The patterns are `none`, `solid`, `mediumGray`, `darkGray`, `lightGray`, `darkHorizontal`, `darkVertical`, `darkDown`, `darkUp`, `darkGrid`, `darkTrellis`, `lightHorizontal`, `lightVertical`, `lightDown`, `lightUp`, `lightGrid`, `lightTrellis`, `gray125` and `gray0625` |
| `border` | object | The edges `left`, `right`, `top`, `bottom` and `diagonal`, each an object of `style` (required) and `color`, and the booleans `diagonalUp` and `diagonalDown`. The styles are `none`, `thin`, `medium`, `dashed`, `dotted`, `thick`, `double`, `hair`, `mediumDashed`, `dashDot`, `mediumDashDot`, `dashDotDot`, `mediumDashDotDot` and `slantDashDot` |
| `numberFormat` | string | A number format code: one or more characters XML 1.0 can hold |
| `alignment` | object | `horizontal` (`general`, `left`, `center`, `right`, `fill`, `justify`, `centerContinuous` or `distributed`), `vertical` (`top`, `center`, `bottom`, `justify` or `distributed`), `wrapText` and `shrinkToFit` (booleans), `indent` (an integer from 0 to 4294967295) and `textRotation` (an integer from 0 to 180, or 255 for stacked text) |
| `protection` | object | `locked` and `hidden`, booleans |

- A color is a string `#RRGGBB` (hex digits of either case), or an object `{"theme": 0 to 11, "tint": -1 to 1}` (`tint` may be left out).
- What a group states replaces the same thing in the cell's format, and what it leaves out stays. A style a `cell` op lays over a cell of a sheet the workbook had is laid over that cell's own format.
- Faults: `required` (hint `name`, `pattern` or `style`), `wrong_type`, `unknown_key` (also inside the groups), `unknown_value` (a spelling that is not in a list above), `out_of_range`, `not_color` (the hint is `#RRGGBB`), `style_name_taken`.
- When a style is used, the refusals `style_items_too_many` (the styles part would hold too many cell formats, fonts or number formats; `args.max` and the hint name the list) and `styles_missing_strict` can come at the op that uses it, or when the workbook is saved.
- A `style` name that no earlier `style` op declared, used by a cell, a column or a `cell` op, is `style_undeclared`.
