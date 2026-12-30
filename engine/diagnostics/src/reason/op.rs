//! The reasons of `op_invalid`, the diagnostic about the ops of a write
//! session. The reasons of `op_refused` are in `reason/refusal.rs`.

use super::{ArgValue, Serialize, Serializer, fmt};

reasons! {
    /// Why an op of a write session is not valid: what `op_invalid` reports.
    /// `hint` of the diagnostic is what each reason defines: the key or op
    /// name to write, or the type, the range, the date form, the byte limit,
    /// or where the JSON parser stopped; the caller's wrong spelling is in
    /// the `location`'s `pointer`, not in the `hint`.
    OpReason {
        /// A line is longer than the most bytes an op may take; `hint` is
        /// that number. The session stops at it.
        TooLarge => "too_large",
        /// A line holds more JSON values than an op may: more than 1,024
        /// (every object, array, string, number, boolean and `null`; the keys
        /// and the object that is the line itself are not counted), or, for a
        /// `rows` op, more than that outside its `rows` and `columns`; `hint`
        /// is that number. The session stops at it.
        ValuesTooMany => "values_too_many",
        /// A line is not JSON; `hint` is where the parser stopped in the line,
        /// as `column 7`.
        Malformed => "malformed",
        /// A line is JSON but not an object.
        NotObject => "not_object",
        /// An object lacks a key it needs; `hint` is the key.
        Required => "required",
        /// An object has a key it does not take; `hint` is the key it is
        /// likely meant to be, or empty.
        UnknownKey => "unknown_key",
        /// A value is not of the type its key takes; `hint` says the type.
        WrongType => "wrong_type",
        /// A value is outside the range its key takes; `hint` says the range.
        OutOfRange => "out_of_range",
        /// A date is not written as `YYYY-MM-DDThh:mm:ssZ`, or is no date of
        /// the calendar; `hint` is the form.
        NotDate => "not_date",
        /// The value of a key that takes one of a set of values (`op`
        /// included) is not one of them; `hint` is the value it is likely
        /// meant to be, when the value is that one written in snake_case,
        /// or empty.
        UnknownValue => "unknown_value",
        /// The first op is not `create` or `open`, or there is no op; `hint`
        /// is the op it is likely meant to be, when its name is `create` or
        /// `open` written in snake_case (such as `open_`), or empty.
        MissingOpen => "missing_open",
        /// A `create` or `open` is not the first op.
        OpenNotFirst => "open_not_first",
        /// The ops end without a `save`.
        MissingSave => "missing_save",
        /// An op follows the `save`.
        LineAfterSave => "line_after_save",
        /// `create` was given an input workbook.
        InputGiven => "input_given",
        /// `open` was given no input workbook.
        InputMissing => "input_missing",
        /// `properties.created` was given for an opened workbook, whose
        /// created date is kept.
        CreatedOnOpen => "created_on_open",
        /// In a created workbook, a `renameSheet`, `deleteSheet`, `moveSheet`,
        /// `setSheetState`, `activateSheet`, `setDefinedName` or
        /// `removeDefinedName` op, or `save`, comes before the first
        /// `addSheet` (which replaces the built-in sheet). `style` is allowed
        /// there, and an op name the engine does not know is `unknown_value`;
        /// `hint` is `addSheet`.
        NoSheetAdded => "no_sheet_added",
        /// A `style` op gives a name an earlier `style` op declared.
        StyleNameTaken => "style_name_taken",
        /// A color is not written as `#RRGGBB`; `hint` is that form.
        NotColor => "not_color",
        /// A `style` name of a cell, a column or a `cell` op is not one an
        /// earlier `style` op declared.
        StyleUndeclared => "style_undeclared",
        /// A tagged cell has more than one tag besides its `style`.
        TagsTooMany => "tags_too_many",
        /// A text is not the date, time, date-time, elapsed time or error
        /// value its type or tag stands for; `hint` is how the type writes
        /// it, such as `YYYY-MM-DD`.
        ValueTextInvalid => "value_text_invalid",
        /// An integer of a cell, or of a bound of a data validation or a
        /// conditional format, fits 64 bits and has an absolute value past
        /// 2^53, which a number cell cannot hold exactly.
        InexactInteger => "inexact_integer",
        /// A range to merge covers one cell, and a merged range covers more
        /// than one.
        SingleCellRange => "single_cell_range",
        /// The `at` of a `cell` op is not a cell reference such as `B3`.
        NotCellReference => "not_cell_reference",
        /// The `range` of a `merge` op is not a range of cells such as
        /// `A1:B2`.
        NotRange => "not_range",
        /// The `columns` of a `columnWidth` op is not a column or a range of
        /// columns such as `B` or `B:D`.
        NotColumns => "not_columns",
        /// The `salt` of a `protectSheet` op is not the base64 of 16 bytes;
        /// `hint` is `16 bytes in base64`.
        NotSalt => "not_salt",
        /// The formula of a cell starts with `=`, which a workbook does not
        /// store.
        FormulaLeadingEquals => "formula_leading_equals",
        /// The formula of a cell cannot be read whole.
        FormulaMalformed => "formula_malformed",
        /// The formula of a cell calls a function whose prefix the compat
        /// table does not say; `hint` is the function's name.
        FormulaPrefixUnknown => "formula_prefix_unknown",
        /// The formula of a cell has whitespace between a function's name and
        /// its `(`; `hint` is the name and `(`, such as `SUM(`.
        FormulaSpaceBeforeParen => "formula_space_before_paren",
        /// A LAMBDA of the formula of a cell has a required parameter after
        /// one that may be left out; `hint` is the first such parameter.
        FormulaRequiredAfterOptional => "formula_required_after_optional",
        /// The formula of a cell holds the spill range operator `#`; `hint`
        /// is the function to write instead, `ANCHORARRAY`.
        FormulaSpillOperator => "formula_spill_operator",
        /// The formula of a cell holds the implicit intersection operator
        /// `@`; `hint` is the function to write instead, `SINGLE`.
        FormulaImplicitIntersection => "formula_implicit_intersection",
        /// The formula of a cell is longer than Excel allows; `hint` is
        /// empty and `max` is the most UTF-16 code units, 8192.
        FormulaTooLong => "formula_too_long",
        /// A formula of a data validation or conditional format rule refers
        /// to another workbook, or is a DDE link.
        FormulaOtherWorkbook => "formula_other_workbook",
        /// A formula of a rule refers to a range of sheets
        /// (`Sheet1:Sheet3!A1`).
        FormulaThreeDReference => "formula_3d_reference",
        /// A formula of a rule holds a structured reference (`Table1[a]`).
        FormulaStructuredReference => "formula_structured_reference",
        /// A formula of a rule holds an array constant (`{1,2}`).
        FormulaArrayConstant => "formula_array_constant",
        /// A formula of a rule holds a `,` outside the arguments of a
        /// function, the union operator.
        FormulaUnionOperator => "formula_union_operator",
        /// A formula of a rule holds whitespace between two values, the
        /// intersection operator.
        FormulaIntersectionOperator => "formula_intersection_operator",
        /// A data validation formula names a LET or LAMBDA parameter, and a
        /// formula of its rule (that one or the other bound) names a sheet,
        /// the rule's own sheet included.
        FormulaLambdaParameter => "formula_lambda_parameter",
        /// In a formula of a rule where a formula (that one or the other
        /// bound) names a sheet, the rule's own sheet included, columns or
        /// rows are written with whitespace around their `:`, or a `:` outside
        /// the arguments of a function does not join, with no whitespace
        /// around it, the two cells of one range or two columns or rows.
        FormulaRangeOperator => "formula_range_operator",
        /// The formula of a list names a sheet, the rule's own sheet
        /// included, uses cells and is not one reference alone; `hint` is
        /// `a defined name`, to give the formula.
        FormulaListNotReference => "formula_list_not_reference",
        /// A formula of a rule is a range alone, and a formula of the rule
        /// (that one or the other bound) names a sheet, the rule's own sheet
        /// included; `hint` is `a defined name`, to give the range.
        FormulaOtherSheetRange => "formula_other_sheet_range",
        /// The `array` of a formula cell is a range whose top-left cell is not
        /// the cell the formula is written in; `hint` is that cell.
        ArrayNotAtCell => "array_not_at_cell",
        /// A key of a `dataValidation` or `conditionalFormat` op (or of the
        /// `alert` or a point of one) is one the op takes, but not with the
        /// `type`, `rule`, `operator` or point `type` the op gives, or not
        /// together with another key it gives (`values` and `formula`,
        /// `orEqual` and `stdDev`, `alert.show: false` and the other keys of
        /// `alert`); `hint` is the values of `type`, `rule`, `operator` or the
        /// point `type` that take the key, separated by `, `, or, for two
        /// keys that exclude each other, the other key.
        KeyNotForType => "key_not_for_type",
        /// The `points` of a `conditionalFormat` op are not as many as its
        /// rule takes; `hint` is that number (`2 or 3`, `2`, or the number of
        /// icons of the icon set).
        PointsCount => "points_count",
        /// The `min` and the `max` of an op are the same kind of literal, or a
        /// date and a date-time, and `min` is greater than `max`; `hint` is
        /// empty.
        MinAfterMax => "min_after_max",
        /// A value of the `values` of a `dataValidation` list holds a comma,
        /// which separates the values of a list; `hint` is empty.
        ListValueComma => "list_value_comma",
        /// A value of the `values` of a `dataValidation` list is the empty
        /// string; `hint` is empty.
        ListValueEmpty => "list_value_empty",
        /// The `values` of a `dataValidation` list, joined by commas, are
        /// longer than Excel allows; `hint` is empty and `max` is the most
        /// UTF-16 code units, 255.
        ListTooLong => "list_too_long",
    }
}
