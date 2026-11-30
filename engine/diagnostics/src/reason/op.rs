//! The reasons of `op_invalid` and `op_refused`, the diagnostics about the
//! ops of a write session.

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
        /// The value of the key `op` is not one the engine takes; `hint` is
        /// the op it is likely meant to be, or empty.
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
    }

    /// Why the engine refuses an op that is valid: what `op_refused`
    /// reports, because of what the workbook holds. `hint` of the diagnostic
    /// is the value of the workbook that decided it.
    OpRefusal {
        /// The package's core properties relationship targets outside the
        /// package, so there is no part to write the dates to; `hint` is its
        /// target.
        CorePropertiesExternal => "core_properties_external",
        /// The package's relationships are not all known, so a relationship
        /// to a core properties part cannot be added without risking a
        /// repeated `Id`; `hint` is the source of the relationship.
        RelationshipsUnknown => "relationships_unknown",
    }
}
