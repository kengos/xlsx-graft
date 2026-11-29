//! The macros the table's data is written with, and the short helpers its
//! rows use. The rows themselves are in `table/functions.rs` and
//! `table/features.rs`; the URLs they cite in `table/sources.rs`.
//!
//! A function's row:
//!
//! ```text
//! "TEXTJOIN" => s(xl(X::V2019), xl(M::V2019), on(L::V24_2), YES, le(N::V14_4), on(O::V8_0)),
//!     prefix: Xlfn, requires: [], sources: S2019,
//!     safety: reviewed(&["https://support.microsoft.com/en-us/excel/functions/textjoin-function"]);
//! ```
//!
//! The six cells are the columns of [`Support`] in order, each typed by its
//! application's versions. `prefix:` is a [`crate::Prefix`] variant: how
//! Excel writes the function's name in a file (`Xlfn` for
//! `_xlfn.TEXTJOIN`). `safety:` is the function's [`Safety`]:
//! `reviewed(&["ECMA-376-1:2016 §18.17.7.306"])` (the sources read on
//! [`REVIEWED_ON`]), `safe(review)` for a review whose day or Excel differs
//! from [`REVIEWED_ON`] / [`REVIEWED_IN`],
//! `dangerous(Danger::Network)` or `unreviewed()`. A function the table
//! does not check against a template's targets yet goes in the
//! `unchecked { ... }` block after the rows, with its safety only:
//! `"SUM" => safety: reviewed(&["ECMA-376-1:2016 §18.17.7.306"]);`. A
//! function the table lists for its safety that ECMA-376-1:2016 §18.17.7
//! does not define (ANCHORARRAY, SINGLE, CALL, COPILOT, REGISTER.ID) goes in
//! the `undefined { ... }` block after that, with its prefix as well:
//! `"ANCHORARRAY" => prefix: Xlfn, safety: reviewed(&["..."]);`. A
//! feature's row starts with its variant and its name instead:
//! `DynamicArray "dynamic_array" => s(...), requires: [], sources: &[...];`,
//! and the rows declare [`Feature`] itself.

use crate::app::{Excel, ExcelMac, GoogleSheets, LibreOffice, Numbers, OnlyOffice, Version};
use crate::entry::{Entry, Fallback};
use crate::row::Support;
use crate::safety::{Danger, Dangerous, Review, Safe, Safety};

/// Expands the function rows into the `FUNCTIONS` slice, and every
/// function's safety, the `unchecked` and `undefined` blocks' included, into
/// `SAFETY`, and the names and prefixes of the `undefined` block into
/// `UNDEFINED`.
macro_rules! functions {
    (
        $(
            $name:literal => $support:expr,
                prefix: $prefix:ident,
                requires: [$($requires:ident),* $(,)?],
                sources: $sources:expr,
                safety: $safety:expr;
        )*
        unchecked {
            $( $unchecked:literal => safety: $unchecked_safety:expr; )*
        }
        undefined {
            $(
                $undefined:literal => prefix: $undefined_prefix:ident,
                    safety: $undefined_safety:expr;
            )*
        }
    ) => {
        /// Every function the table checks against a template's targets,
        /// in the table's order.
        pub(crate) static FUNCTIONS: &[Row] = &[$(
            Row {
                name: $name,
                prefix: $crate::Prefix::$prefix,
                support: $support,
                requires: &[$(Feature::$requires),*],
                sources: $sources,
            },
        )*];

        /// Every function's safety: those of `FUNCTIONS` in its order,
        /// then those of the `unchecked` block, then those of the
        /// `undefined` block.
        pub(crate) static SAFETY: &[SafetyRow] = &[
            $( SafetyRow { name: $name, safety: $safety }, )*
            $( SafetyRow { name: $unchecked, safety: $unchecked_safety }, )*
            $( SafetyRow { name: $undefined, safety: $undefined_safety }, )*
        ];

        /// The `undefined` block: the name and the prefix of each function
        /// the table lists for its safety that ECMA-376-1:2016 §18.17.7 does
        /// not define.
        pub(crate) static UNDEFINED: &[(&str, $crate::Prefix)] =
            &[ $( ($undefined, $crate::Prefix::$undefined_prefix), )* ];
    };
}

/// Expands the feature rows into [`Feature`] and its rows.
macro_rules! features {
    ($(
        $(#[$meta:meta])*
        $variant:ident $name:literal => $support:expr,
            requires: [$($requires:ident),* $(,)?],
            sources: $sources:expr;
    )*) => {
        /// A feature of a workbook that not every application has. Its order
        /// is the order of the rows, which orders what is reported of them.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Feature {
            $( $(#[$meta])* $variant, )*
        }

        impl Feature {
            /// Every feature, in the table's order.
            pub const ALL: &'static [Feature] = &[ $( Feature::$variant, )* ];

            /// The stable snake_case name.
            #[must_use]
            pub fn as_str(self) -> &'static str {
                match self { $( Feature::$variant => $name, )* }
            }

            /// The feature's row.
            #[must_use]
            pub fn row(self) -> &'static Row {
                match self { $( Feature::$variant => {
                    static ROW: Row = Row {
                        name: $name,
                        prefix: $crate::Prefix::Bare,
                        support: $support,
                        requires: &[$(Feature::$requires),*],
                        sources: $sources,
                    };
                    &ROW
                } )* }
            }
        }
    };
}

// After the macros: a `macro_rules!` is in scope only below its definition.
mod features;
mod functions;
mod sources;

pub use features::Feature;
pub(crate) use functions::{FUNCTIONS, SAFETY, UNDEFINED};

/// A row's six cells, in column order.
const fn s(
    excel: Entry<Excel>,
    excel_mac: Entry<ExcelMac>,
    libreoffice: Entry<LibreOffice>,
    google_sheets: Entry<GoogleSheets>,
    numbers: Entry<Numbers>,
    onlyoffice: Entry<OnlyOffice>,
) -> Support {
    Support::new(
        excel,
        excel_mac,
        libreoffice,
        google_sheets,
        numbers,
        onlyoffice,
    )
}

/// Added in `version`.
const fn on<V: Version>(version: V) -> Entry<V> {
    Entry::added(version)
}

/// An Excel function added in `version`: in an older Excel the formula
/// evaluates to `#NAME?`, shown with its `_xlfn.` prefix where Excel
/// writes one.
const fn xl<V: Version>(version: V) -> Entry<V> {
    Entry::added(version).fallback(Fallback::NameError)
}

/// Present in `version`, not known before it.
const fn le<V: Version>(version: V) -> Entry<V> {
    Entry::at_most(version)
}

/// Missing through `missing`, present from `present` on.
const fn between<V: Version>(missing: V, present: V) -> Entry<V> {
    Entry::between(missing, present)
}

/// In no version.
const fn no<V: Version>() -> Entry<V> {
    Entry::never()
}

/// Not known.
const fn unk<V: Version>() -> Entry<V> {
    Entry::unknown()
}

/// Google Sheets has it.
const YES: Entry<GoogleSheets> = Entry::added(GoogleSheets::Current);

/// The day the definitions of the `reviewed(...)` rows were read.
const REVIEWED_ON: &str = "2026-11-05";
/// The [`Review::version`] of the `reviewed(...)` rows: Excel for Microsoft
/// 365 in the month of [`REVIEWED_ON`]. The review read the definitions
/// only (ECMA-376-1:2016 §18.17.7 and the pages at Microsoft); it did not
/// compute any formula in Excel.
const REVIEWED_IN: &str = "Excel 365, 2026-11";

/// Reviewed safe by reading `sources` on [`REVIEWED_ON`], with no denial
/// scheduled.
const fn reviewed(sources: &'static [&'static str]) -> Safety {
    safe(Review {
        on: REVIEWED_ON,
        version: REVIEWED_IN,
        sources,
    })
}

/// Reviewed safe by `review`, with no denial scheduled.
const fn safe(review: Review) -> Safety {
    Safety::ReviewedSafe(Safe {
        review,
        scheduled: None,
    })
}

/// Dangerous for `danger`, denied by every version of xlsx-graft.
const fn dangerous(danger: Danger) -> Safety {
    Safety::Dangerous(Dangerous {
        danger,
        denied_since: None,
        advisory: None,
    })
}

/// Not reviewed yet.
const fn unreviewed() -> Safety {
    Safety::Unreviewed
}

#[cfg(test)]
mod safety_tests;
#[cfg(test)]
mod tests;
