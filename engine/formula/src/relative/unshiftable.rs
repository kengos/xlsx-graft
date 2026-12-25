//! [`Unshiftable`]: why a formula is not shifted.

/// Why [`RelativeFormula::read`] or [`RelativeFormula::shifted`] returns no
/// value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unshiftable {
    /// The text has a place that cannot be read, for one of the reasons
    /// [`MalformedReason`](crate::MalformedReason) lists.
    #[error("the formula has a place that cannot be read")]
    Malformed,
    /// The text can be read in two ways, or has a form Excel is not known to
    /// save, so that shifting what [`Facts`](crate::Facts) states as
    /// references could write a wrong formula. Some such formulas are
    /// correct ones. The forms are:
    ///
    /// - a word in the form of a cell where no cell reference starts and no
    ///   `(` follows (`A1 (B2)`, `Q1!A1`, `S1:S3!A1`);
    /// - a `!` that ends neither a sheet prefix nor the name of an external
    ///   book (`app|topic!A1`, `1:3!A1`), or a cell, column or row in an
    ///   external book with no sheet (`[1]!A1`);
    /// - a `:` outside whole columns, whole rows and sheet prefixes with
    ///   something other than a cell, a table reference, parentheses or a
    ///   call on one side (`A1:MyName`, `A1#:B2`);
    /// - a sheet prefix of two sheets with no cell, column or row right
    ///   after it (`A:S!C`);
    /// - whole columns or whole rows followed directly by something other
    ///   than these: the end of the formula, a space, `,`, `;`, `)`, `}` or
    ///   an operator (`#` is not one of the allowed operators). Examples are
    ///   `A:T[a]`, `1:3A!B1` and `A:S#`;
    /// - a space other than the space, tab, CR and LF characters (U+3000).
    #[error("the formula can be read in two ways")]
    Ambiguous,
    /// A shifted column or row would not be on a worksheet, which ends at
    /// column `XFD` and row 1,048,576.
    #[error("a shifted reference is off the worksheet")]
    OffSheet,
}
