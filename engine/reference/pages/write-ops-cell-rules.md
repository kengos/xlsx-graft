---
title: Write ops for data validation and conditional formatting
summary: The write ops that add or remove the rules of a range of one sheet - dataValidation, conditionalFormat, removeDataValidation and removeConditionalFormat - with the keys each takes, the keys each type or rule takes, an example of each type and rule, and the faults.
tools: []
---

# Write ops for data validation and conditional formatting

Each of these ops names the sheet it applies to as `sheet` and a range of that sheet as `range`. A sheet is one the session added with `addSheet`, or one the workbook had. `dataValidation` and `conditionalFormat` add a rule to either kind of sheet. `removeDataValidation` and `removeConditionalFormat` apply to a sheet the workbook had only: on a sheet the session added they are refused as `remove_data_validation_on_added_sheet` or `remove_conditional_format_on_added_sheet`, because that sheet holds no rule from before the session. A sheet that is not a worksheet (a chartsheet, a dialogsheet or a macro sheet) is refused as `not_worksheet`, as for the ops of `write-ops-content`.

**Range.** `range` is one range (`A1:B10`) or one cell (`C3`); the corners may be given in either order. A whole column (`A:A`), a whole row and a list of ranges are `not_range`.

**Integers.** A key that takes an integer (the value of a `whole` bound and of a `textLength` bound, `rank`, `stdDev`) is read from a JSON number written without a fractional part or an exponent; a number written as `2.0` is `wrong_type`, although it has no fractional part. `rank` and `stdDev` are read as an integer of 0 or more (a negative one is `wrong_type`); 0 or one past their range is `out_of_range`.

**Bounds.** A bound (`min`, `max`, `value` and the `value` of a point) is a JSON number, or an object with one tag: `{"number": 1}` (the same as `1`), `{"date": "2026-01-01"}`, `{"time": "13:30"}`, `{"datetime": "2026-01-01T13:30"}`, `{"formula": "Settings!$B$1"}` (written without the `=`) or `{"string": "Closed"}`. An object with more than one key is `tags_too_many`; an object with one key that is none of these tags is `unknown_key`; an object with no key is `wrong_type`. Each type of data validation and each rule takes some of the forms, as the tables below say; a form it does not take is `wrong_type`, and its `hint` lists the forms it takes. A tag whose value is of the wrong type is `wrong_type` too, with the type of the value as the `hint` (`a string`; `an integer` or `a number` for the `number` tag) and the tag as the pointer, such as `/min/date`.

**Large integers.** An integer of a bound past 2^53 (9007199254740992) in absolute value is `inexact_integer` when it fits 64 bits (-9223372036854775808 to 18446744073709551615). Two such integers are `out_of_range` instead: a negative `textLength` bound, and the `value` of a `percent` or `percentile` point, which takes 0 to 100 only. An integer that does not fit 64 bits is read as a floating point number: a `whole` or `textLength` bound answers `wrong_type`, and every other bound or point that takes a number answers as for any other number (`decimal` accepts it, rounded).

**Styles.** The `style` of a `conditionalFormat` is the name of a style that a `style` op declared (see `write-ops-workbook`). The cells for which the rule holds get that style; only the number format, the font style, color, underline and strike-through, the fill and the borders of a style apply to them, and a style that declares `font.name`, `font.size`, `alignment` or `protection` is refused as `style_not_differential`.

**Formulas of rules.** The engine does not check that a sheet a formula of a rule names is in the workbook, neither when the op is read nor at `save`, so name only sheets that the workbook has (a `formula_sheet_missing` is found for the formula of `setDefinedName` only). When a formula of a rule names a sheet, the rule's own sheet included, every formula of that rule, `min` and `max` alike, is held to the stricter forms that `diagnostics-write` gives for such a rule.

**Sheets renamed or deleted later.** A formula of a rule keeps referring to the sheets it names at the time its op is read: a later `renameSheet` writes the new name of the sheet into the formula, and a later `deleteSheet` of a sheet it names writes `#REF!` in place of the reference. A sheet added later with the deleted name does not change the formula back. If a formula is then longer than 8,192 UTF-16 code units, `save` fails with `formula_too_long` (`op_refused`) at the line of the op that added the rule. A formula that a `cell`, `rows`, `appendRows` or `replaceRows` op wrote is not changed by a later `renameSheet` or `deleteSheet`, so rename a sheet before writing such formulas that name it.

**Other limits.** A title is 1 to 32 characters, the message of a `prompt` or a `text` is 1 to 255 characters and the message of an `alert` is 1 to 224, counted as UTF-16 code units. A session holds at most 65,534 data validations and at most 65,536 conditional format rules added by its ops, over all its sheets (`data_validations_too_many`, `args.max` 65534, and `conditional_formats_too_many`, `args.max` 65536); the rules of a sheet that is deleted are not counted, and a data validation that the session added and a `removeDataValidation` removed is still counted.

**Names from other tools.** An op takes only the keys of its table; any other key is `unknown_key`. This table gives the key to use for the name another tool or the file format uses.

| Name in the file format or in openpyxl | Key of these ops |
| --- | --- |
| sqref | `range` |
| operator (`between`, `lessThan`, ...) | `operator`, with the same names |
| formula1, formula2 of a comparison | `min` and `max` (between, notBetween), or `value` (the other operators) |
| formula1 of a list | `values` (the items) or `formula` (a range or a formula) |
| formula1 of a custom type | `formula` |
| showDropDown | `dropdown`, which has the opposite meaning: `true` shows the arrow, and `true` when left out |
| allowBlank | `allowBlank` |
| showInputMessage, promptTitle, prompt | `prompt` with `title` and `message` |
| showErrorMessage, errorStyle, errorTitle, error | `alert` with `show`, `style`, `title` and `message` |
| cfvo (a threshold) | a point of `points`, with `type` and `value` |
| dxfId, dxf | `style`, the name of a declared style |
| top10 with bottom or percent | rule `top` or `bottom`, with `rank` and `percent` |
| stopIfTrue | `stopIfTrue` |

## dataValidation

Adds a data validation to a range: the values the cells of the range accept.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `dataValidation` |
| `sheet` | string, required | The sheet |
| `range` | string, required | The range or cell the validation applies to |
| `type` | string, required | `whole`, `decimal`, `date`, `time`, `textLength`, `list` or `custom` |
| `operator` | string | Types `whole`, `decimal`, `date`, `time` and `textLength`, where it is required: `between`, `notBetween`, `equal`, `notEqual`, `lessThan`, `lessThanOrEqual`, `greaterThan` or `greaterThanOrEqual` |
| `min` | bound | The lower bound; required with `between` and `notBetween`, and no other operator takes it |
| `max` | bound | The upper bound; required with `between` and `notBetween`, and no other operator takes it |
| `value` | bound | The bound; required with the other six operators, and `between` and `notBetween` do not take it |
| `values` | array of strings | Type `list`: the items, 1 or more, each 1 or more characters with no comma. The items and their commas are at most 255 UTF-16 code units in all |
| `formula` | string | Type `list`: a range or a formula that gives the items, such as `Lists!$A$1:$A$20` (a list takes `values` or `formula`, not both). A list formula that names a sheet and uses cells must be one reference alone; give any other formula a defined name (`setDefinedName`) and write that name. Type `custom`: the formula that must be true, such as `COUNTIF($A:$A,A1)=1`. Written without the `=` |
| `allowBlank` | boolean | `true` accepts an empty cell. `true` when left out |
| `dropdown` | boolean | Type `list`: `true` shows the arrow of the list. `true` when left out |
| `prompt` | object | The message shown when a cell of the range is selected, with the keys of the table of `prompt` below |
| `alert` | object | What happens when a cell is given a value the type does not accept, with the keys of the table of `alert` below. A stop alert with no title or message when left out |

The forms a bound takes, by type:

| Type | A bound is |
| --- | --- |
| whole | an integer (`1.5` is `wrong_type`), `{"number": integer}` or `{"formula"}` |
| decimal | a number, `{"number"}` or `{"formula"}` |
| textLength | an integer of 0 or more (a negative one is `out_of_range`), `{"number"}` or `{"formula"}` |
| date | `{"date"}`, `{"datetime"}` or `{"formula"}` |
| time | `{"time"}` or `{"formula"}` |

The keys of `prompt` and of `alert`:

| Key of the object | Type | Meaning |
| --- | --- | --- |
| prompt.title | string | The title, 1 to 32 characters |
| prompt.message | string, required | The message, 1 to 255 characters |
| alert.show | boolean | `false` shows no message and accepts the value; `style`, `title` and `message` are then `key_not_for_type`. `true` when left out |
| alert.style | string | `stop` (refuses the value), `warning` or `information`. `stop` when left out |
| alert.title | string | The title, 1 to 32 characters |
| alert.message | string | The message, 1 to 224 characters |

An example of each type, in one session:

```ndjson
{"op":"create"}
{"op":"addSheet","name":"Orders"}
{"op":"addSheet","name":"Settings"}
{"op":"addSheet","name":"Lists"}
{"op":"dataValidation","sheet":"Orders","range":"A2:A100","type":"whole","operator":"between","min":1,"max":{"formula":"Settings!$B$1"},"prompt":{"title":"Quantity","message":"A whole number from 1"},"alert":{"style":"stop","title":"Quantity","message":"Enter a whole number"}}
{"op":"dataValidation","sheet":"Orders","range":"B2:B100","type":"decimal","operator":"greaterThanOrEqual","value":0,"allowBlank":false}
{"op":"dataValidation","sheet":"Orders","range":"C2:C100","type":"date","operator":"greaterThan","value":{"date":"2026-01-01"},"alert":{"style":"warning"}}
{"op":"dataValidation","sheet":"Orders","range":"D2:D100","type":"time","operator":"notBetween","min":{"time":"00:00"},"max":{"time":"06:00"}}
{"op":"dataValidation","sheet":"Orders","range":"E2:E100","type":"textLength","operator":"lessThanOrEqual","value":20,"alert":{"show":false}}
{"op":"dataValidation","sheet":"Orders","range":"F2:F100","type":"list","values":["Open","Shipped","Closed"],"dropdown":true}
{"op":"dataValidation","sheet":"Orders","range":"G2","type":"list","formula":"Lists!$A$1:$A$20"}
{"op":"dataValidation","sheet":"Orders","range":"H2:H100","type":"custom","formula":"COUNTIF($H:$H,H2)=1"}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}
```

- Faults: `required`, `wrong_type`, `unknown_key`, `unknown_value` (a `type`, `operator`, `alert.style`), `not_range`, `key_not_for_type` (a key that the `type` or the `operator` does not take, such as `dropdown` with `type` `date`, `min` with `operator` `equal`, or `values` with `formula`; the `hint` lists the types or operators that take the key, or names the other key of an exclusive pair), `tags_too_many`, `inexact_integer` (an integer of a bound that fits 64 bits and is past 2^53 in absolute value), `out_of_range` (a negative `textLength` bound, an empty `values`, an empty title or message, or one longer than its limit), `list_value_empty` and `list_value_comma` (the pointer is `/values/N`), `list_too_long` (`args.max` 255), `min_after_max` (`min` greater than `max` when neither is a formula; a `date` and a `datetime` bound are compared with each other too), `value_text_invalid` (a date, time or date-time tag of a bound that is not a date, time or date-time), `formula_*` (see `diagnostics-write`).
- Refusals: `data_validations_too_many` (`args.max` 65534, counted over the whole session, and for each list of a sheet), `data_validation_overlap` (the range shares a cell with a data validation of the sheet; the `hint` is the range of that data validation that shares a cell, one of its ranges when it has several), `rule_ranges_too_many` (`args.max` 262144), `date_out_of_range` (a date or date-time tag of a bound with no serial date-time in the date system of the workbook), `formula_too_long` (`args.max` 8192; a formula of the rule is longer than 8,192 UTF-16 code units once later `renameSheet` and `deleteSheet` ops are written into it, found at `save` and reported at the line of this op), `sheet_missing`, `not_worksheet`.

## conditionalFormat

Adds a conditional format rule to a range: the cells of the range for which the rule holds get a style, or are drawn with a color scale, data bars or icons.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `conditionalFormat` |
| `sheet` | string, required | The sheet |
| `range` | string, required | The range or cell the rule applies to |
| `rule` | string, required | One of the rules of the table of rules below |
| `operator` | string | Rule `cellIs`, where it is required; the same eight names as `dataValidation` |
| `min` | bound | Rule `cellIs` with `between` or `notBetween`: a number, `{"number"}`, `{"string"}`, `{"date"}`, `{"time"}`, `{"datetime"}` or `{"formula"}` |
| `max` | bound | Rule `cellIs` with `between` or `notBetween` |
| `value` | bound | Rule `cellIs` with the other six operators |
| `formula` | string | Rule `expression`, required: a formula, written without the `=`, true for the cells that get the style, written for the top-left cell of the range |
| `text` | string | Rules `containsText`, `notContainsText`, `beginsWith` and `endsWith`, required: 1 to 255 characters |
| `rank` | integer | Rules `top` and `bottom`, required: 1 to 1000, or 1 to 100 with `percent` |
| `percent` | boolean | Rules `top` and `bottom`: `true` counts `rank` as a percent. `false` when left out |
| `orEqual` | boolean | Rules `aboveAverage` and `belowAverage`: `true` includes the cells equal to the average. `false` when left out. Not with `stdDev` |
| `stdDev` | integer | Rules `aboveAverage` and `belowAverage`: 1 to 3 standard deviations from the average. Not with `orEqual` |
| `period` | string | Rule `timePeriod`, required: `today`, `yesterday`, `tomorrow`, `last7Days`, `thisWeek`, `lastWeek`, `nextWeek`, `thisMonth`, `lastMonth` or `nextMonth` |
| `points` | array of objects | Rules `colorScale` (2 or 3 points, required), `dataBar` (2 points; `min` and `max` when left out) and `iconSet` (one point for each icon of the set, required) |
| `color` | color | Rule `dataBar`, required: the color of the bars, read as the colors of a `style` are (`#RRGGBB` or `{"theme", "tint"}`) |
| `iconSet` | string | Rule `iconSet`, required: `3Arrows`, `3ArrowsGray`, `3Flags`, `3TrafficLights1`, `3TrafficLights2`, `3Signs`, `3Symbols`, `3Symbols2`, `4Arrows`, `4ArrowsGray`, `4RedToBlack`, `4Rating`, `4TrafficLights`, `5Arrows`, `5ArrowsGray`, `5Rating` or `5Quarters` |
| `reverse` | boolean | Rule `iconSet`: `true` reverses the order of the icons. `false` when left out |
| `showValue` | boolean | Rules `dataBar` and `iconSet`: `false` hides the value of the cell. `true` when left out |
| `style` | string | The style the cells get. Required by every rule but `colorScale`, `dataBar` and `iconSet`, which take none |
| `stopIfTrue` | boolean | `true` stops the rules after this one for a cell this rule holds for. `false` when left out. Not for `colorScale`, `dataBar` and `iconSet` |

A point of `points` has these keys:

| Key of the object | Type | Meaning |
| --- | --- | --- |
| point.type | string, required | `min`, `max`, `number`, `percent`, `percentile` or `formula`. An `iconSet` takes `number`, `percent`, `percentile` and `formula` |
| point.value | bound | A number or `{"formula"}`; a `formula` point takes `{"formula"}` only. The formula of a point names no sheet, the rule's own sheet included (`formula_threshold_other_sheet`). `percent` and `percentile` take 0 to 100. Required by every type but `min` and `max`, which take none |
| point.color | color | The color at the point. Required by a `colorScale`; a `dataBar` and an `iconSet` take none |

The rules, and the keys each takes beyond `op`, `sheet`, `range` and `rule`:

| Rule | The cells that get it | Keys |
| --- | --- | --- |
| cellIs | a cell compared with a bound | operator, min and max or value, style, stopIfTrue |
| expression | a formula that is true | formula, style, stopIfTrue |
| colorScale | a color that depends on the value | points |
| dataBar | a bar that depends on the value | color, points, showValue |
| iconSet | an icon that depends on the value | iconSet, points, reverse, showValue |
| top, bottom | the highest or lowest values | rank, percent, style, stopIfTrue |
| aboveAverage, belowAverage | the values above or below the average | orEqual or stdDev, style, stopIfTrue |
| uniqueValues, duplicateValues | the values that occur once, or more than once | style, stopIfTrue |
| containsText, notContainsText, beginsWith, endsWith | the text cells that do or do not contain, begin or end with the text | text, style, stopIfTrue |
| containsBlanks, notContainsBlanks | the empty cells, or the others | style, stopIfTrue |
| containsErrors, notContainsErrors | the cells with an error value, or the others | style, stopIfTrue |
| timePeriod | the dates in a period | period, style, stopIfTrue |

An example of each rule, in one session:

```ndjson
{"op":"create"}
{"op":"style","name":"Red","font":{"bold":true,"color":"#9C0006"},"fill":{"pattern":"solid","foreground":"#FFC7CE"}}
{"op":"addSheet","name":"Orders"}
{"op":"conditionalFormat","sheet":"Orders","range":"A2:A100","rule":"cellIs","operator":"greaterThan","value":1000,"style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"B2:B100","rule":"cellIs","operator":"between","min":{"date":"2026-01-01"},"max":{"date":"2026-12-31"},"style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"A2:H100","rule":"expression","formula":"$H2=\"Closed\"","style":"Red","stopIfTrue":true}
{"op":"conditionalFormat","sheet":"Orders","range":"C2:C100","rule":"colorScale","points":[{"type":"min","color":"#F8696B"},{"type":"percentile","value":50,"color":"#FFEB84"},{"type":"max","color":"#63BE7B"}]}
{"op":"conditionalFormat","sheet":"Orders","range":"D2:D100","rule":"dataBar","color":"#638EC6","showValue":false}
{"op":"conditionalFormat","sheet":"Orders","range":"E2:E100","rule":"iconSet","iconSet":"3TrafficLights1","points":[{"type":"percent","value":0},{"type":"percent","value":33},{"type":"percent","value":67}],"reverse":true}
{"op":"conditionalFormat","sheet":"Orders","range":"F2:F100","rule":"top","rank":10,"percent":true,"style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"F2:F100","rule":"bottom","rank":3,"style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"G2:G100","rule":"aboveAverage","stdDev":2,"style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"G2:G100","rule":"belowAverage","orEqual":true,"style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"H2:H100","rule":"uniqueValues","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"H2:H100","rule":"duplicateValues","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"I2:I100","rule":"containsText","text":"urgent","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"I2:I100","rule":"notContainsText","text":"urgent","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"J2:J100","rule":"beginsWith","text":"A-","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"J2:J100","rule":"endsWith","text":"-Z","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"K2:K100","rule":"containsBlanks","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"K2:K100","rule":"notContainsBlanks","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"L2:L100","rule":"containsErrors","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"L2:L100","rule":"notContainsErrors","style":"Red"}
{"op":"conditionalFormat","sheet":"Orders","range":"M2:M100","rule":"timePeriod","period":"last7Days","style":"Red"}
{"op":"save","properties":{"created":"2026-01-01T00:00:00Z","modified":"2026-11-30T12:00:00Z"}}
```

- Faults: `required`, `wrong_type`, `unknown_key`, `unknown_value` (a `rule`, `operator`, `period`, `iconSet`, a point's `type`), `not_range`, `key_not_for_type` (a key that the `rule` does not take, such as `rank` with `cellIs`, `min` with `greaterThan`, `style` with `dataBar`, or the `value` of a `min` point; the `hint` lists the rules, operators or point types that take the key, and for a `style` or a `stopIfTrue` of a rule that draws its own look it is `every rule but colorScale, dataBar, iconSet`; `orEqual` with `stdDev` is also this reason), `points_count` (the number of `points` is not the number the rule takes; the `hint` is `2 or 3`, `2` or the number of icons), `tags_too_many`, `inexact_integer` (as for `dataValidation`), `out_of_range` (a `rank`, `stdDev`, `text`, or a percent or percentile outside its range), `not_color` (the `color` of the op or of a point), `min_after_max`, `value_text_invalid` (as for `dataValidation`, for the bounds of a `cellIs` rule), `style_undeclared` (a `style` that no earlier `style` op declared), `formula_*` (see `diagnostics-write`).
- Refusals: `conditional_formats_too_many` (`args.max` 65536, counted over the whole session), `style_not_differential` (the `style` declares `font.name`, `font.size`, `alignment` or `protection`), `date_out_of_range` (as for `dataValidation`, for the bounds of a `cellIs` rule), `formula_threshold_other_sheet` (the formula of a point names a sheet, the rule's own sheet included), `sheet_missing`, `not_worksheet`.

## removeDataValidation

Removes the data validations of a sheet the workbook had whose range lies inside `range`.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `removeDataValidation` |
| `sheet` | string, required | A sheet the workbook had |
| `range` | string, required | The range; a data validation whose range is inside it is removed |

An example, in a session that opens a workbook (it is not run as a page example, which has no workbook to open):

```text
{"op":"open"}
{"op":"removeDataValidation","sheet":"Orders","range":"A1:A100"}
{"op":"save"}
```

- Faults: `required`, `wrong_type`, `unknown_key`, `not_range`.
- Refusals: `remove_data_validation_on_added_sheet` (the pointer is `/op`), `data_validation_missing` (no data validation of the sheet lies inside the range), `rule_partly_in_range` (a data validation lies partly inside the range; the `hint` is the smallest range that holds every range of that data validation, which is its range when it has one), `rule_ranges_too_many` (`args.max` 262144), `sheet_missing`, `not_worksheet`.

## removeConditionalFormat

Removes the conditional format rules of a sheet the workbook had whose range lies inside `range`.

| Key | Type | Meaning |
| --- | --- | --- |
| `op` | string, required | `removeConditionalFormat` |
| `sheet` | string, required | A sheet the workbook had |
| `range` | string, required | The range; a rule whose range is inside it is removed |

```text
{"op":"open"}
{"op":"removeConditionalFormat","sheet":"Orders","range":"A1:M100"}
{"op":"save"}
```

- Faults: `required`, `wrong_type`, `unknown_key`, `not_range`.
- Refusals: `remove_conditional_format_on_added_sheet` (the pointer is `/op`), `conditional_format_missing` (no rule of the sheet lies inside the range), `rule_partly_in_range` (a rule lies partly inside the range; the `hint` is the smallest range that holds every range of that rule, which is its range when it has one), `sheet_missing`, `not_worksheet`.
