//! The core properties part (`docProps/core.xml`, ECMA-376-2:2021 §8) of a
//! package: [`set_core_dates`] gives it the dates a workbook was created and
//! last modified, by adding the part to a package that has none or by
//! writing the `dcterms:modified` of the one it has anew. The dates are a
//! [`CoreDates`], whole seconds in UTC; the engine reads no clock, so the
//! caller says what they are.
//!
//! `rewrite` holds the rewriter of an existing part.

mod rewrite;

use crate::{Link, LinkSource, PackageEdit, PartRewriter, PartWriter, WriteError, WriteLimits};
use rewrite::ModifiedRewriter;
use std::io::{Read, Seek, Write};
use thiserror::Error;
use xlsx_graft_cell::DateTime;
use xlsx_graft_package::{ContentType, Package, PartName, Relationship, Target};

/// The content type of a core properties part (ECMA-376-2:2021 Annex E, Table
/// E.2), the `Override` that [`set_core_dates`] writes for a part it adds.
pub const CORE_PROPERTIES_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-package.core-properties+xml";

/// The `Type` of the package relationship to a core properties part
/// (ECMA-376-2:2021 Annex E, Table E.3).
pub const CORE_PROPERTIES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";

/// A `Type` of the package relationship to a core properties part that
/// ECMA-376-2:2021 (Annex E, Table E.3) does not list, but that some
/// applications write in the workbooks they make. [`set_core_dates`] also
/// finds a part by it.
const OLDER_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/metadata/core-properties";

/// The name of the core properties part [`set_core_dates`] adds.
const NEW_PART: &str = "/docProps/core.xml";

/// The namespace of the elements of the core properties part that are Dublin
/// Core terms: `dcterms:created` and `dcterms:modified`.
const TERMS: &str = "http://purl.org/dc/terms/";

/// The namespace of `xsi:type`.
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The date a workbook was created and the date it was last modified, as
/// [`set_core_dates`] writes them: a [`DateTime`] taken as UTC, to the
/// second, written as `YYYY-MM-DDThh:mm:ssZ` (W3CDTF).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreDates {
    created: DateTime,
    modified: DateTime,
}

/// Why a [`CoreDates`] was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CoreDatesError {
    /// A date has a millisecond other than 0. Core properties dates are
    /// written to the second, so the date is not accepted.
    #[error("the {field} date has a millisecond, but a core property is written to the second")]
    Fraction {
        /// Which date: `created` or `modified`.
        field: &'static str,
    },
}

impl CoreDates {
    /// The dates `created` and `modified`, UTC.
    ///
    /// # Errors
    ///
    /// [`CoreDatesError::Fraction`] when a date has a millisecond other
    /// than 0; `created` is checked first.
    pub fn new(created: DateTime, modified: DateTime) -> Result<Self, CoreDatesError> {
        for (field, date) in [("created", created), ("modified", modified)] {
            if date.time().millisecond() != 0 {
                return Err(CoreDatesError::Fraction { field });
            }
        }
        Ok(Self { created, modified })
    }

    /// The date the workbook was created.
    #[must_use]
    pub fn created(&self) -> DateTime {
        self.created
    }

    /// The date the workbook was last modified.
    #[must_use]
    pub fn modified(&self) -> DateTime {
        self.modified
    }
}

/// `date` as W3CDTF text in UTC, to the second: `2026-11-28T12:34:56Z`.
fn text(date: DateTime) -> String {
    let time = date.time();
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        date.date(),
        time.hour(),
        time.minute(),
        time.second()
    )
}

/// Gives the package the dates `dates`.
///
/// - When the package has a relationship of a core properties type
///   ([`CORE_PROPERTIES_RELATIONSHIP_TYPE`], or the older `Type` some
///   applications write, `OLDER_RELATIONSHIP_TYPE`) to a part inside the
///   package, that part is rewritten. Each `dcterms:modified` child of its
///   root is replaced as a whole (start tag, content and end tag) by an
///   element that declares its own namespaces, has
///   `xsi:type="dcterms:W3CDTF"` and holds `dates.modified()`; the attributes
///   of the element read are not kept, since ECMA-376-2:2021 §8.3.4.3
///   requires `xsi:type` on `modified` and does not allow `xml:lang` on it.
///   When the root has no such child, one is added before the end of the
///   root. **The part's `dcterms:created` and every other element and
///   attribute are kept as they were read**, so `dates.created()` is not
///   written when the part exists.
/// - When the package has no relationship of a core properties type,
///   `/docProps/core.xml` is added, with `dcterms:created` and
///   `dcterms:modified`, an `Override` of [`CORE_PROPERTIES_CONTENT_TYPE`]
///   and a package relationship of [`CORE_PROPERTIES_RELATIONSHIP_TYPE`].
/// - When the package has such a relationship only to a target outside the
///   package, nothing is added (a package has at most one core properties
///   relationship, ECMA-376-2:2021 §8.2) and the call fails.
///
/// The part is written when [`PackageEdit::finish`] runs, so a core
/// properties part that cannot be read is a diagnostic of `finish`.
///
/// # Errors
///
/// [`WriteError::CorePropertiesExternal`] when the package's core properties
/// relationships all target outside the package (the part an internal
/// relationship targets is rewritten, whether or not an external one is there
/// too).
///
/// The errors of [`PackageEdit::replace`] for the part found, such as
/// [`WriteError::PartMissing`] when the edit removed it, and of
/// [`PackageEdit::add`] for the part added, such as
/// [`WriteError::PartExists`] when the package holds an entry named
/// `/docProps/core.xml` that no package relationship names, and
/// [`WriteError::RelationshipsUnknown`] when the package's relationships are
/// not all known: for a core properties relationship that targets no part of
/// the package, `Package::relationships_known` returns false.
pub fn set_core_dates<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    dates: &CoreDates,
    limits: &WriteLimits,
) -> Result<(), WriteError> {
    let modified = text(dates.modified());
    match existing(edit.package_mut()) {
        Core::Part(name) => {
            let rewriter: Box<dyn PartRewriter> = Box::new(ModifiedRewriter {
                modified,
                limits: *limits,
            });
            edit.replace(&name, rewriter)
        }
        Core::External(target) => Err(WriteError::CorePropertiesExternal { target }),
        Core::Absent => add(edit, dates, modified),
    }
}

/// Adds `/docProps/core.xml` with the dates `dates` (`modified` is the text
/// of the modified date) and a package relationship to it.
fn add<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    dates: &CoreDates,
    modified: String,
) -> Result<(), WriteError> {
    let name = built(PartName::parse(NEW_PART), NEW_PART)?;
    let media = built(
        ContentType::parse(CORE_PROPERTIES_CONTENT_TYPE).ok_or(()),
        CORE_PROPERTIES_CONTENT_TYPE,
    )?;
    let link = Link {
        source: LinkSource::Package,
        rel_type: CORE_PROPERTIES_RELATIONSHIP_TYPE.to_owned(),
    };
    let writer = CoreWriter {
        created: text(dates.created()),
        modified,
    };
    edit.add(name, media, Box::new(writer), Some(link))?;
    Ok(())
}

/// `value`, or an error when it is an `Err`. The `Err` is never returned for
/// the callers of this module: the name `NEW_PART` and the content type
/// `CORE_PROPERTIES_CONTENT_TYPE` are constants, and a unit test checks that
/// they parse. `WriteError` has no variant for "a constant of the engine is
/// not valid" (`BlankUnreadable` is the one for the built-in workbook), so
/// the error is [`WriteError::PartExists`] naming `name`.
fn built<T, E>(value: Result<T, E>, name: &str) -> Result<T, WriteError> {
    value.map_err(|_| WriteError::PartExists {
        name: name.to_owned(),
    })
}

/// What the package says about its core properties part.
enum Core {
    /// A relationship of a core properties type targets this part, inside
    /// the package.
    Part(PartName),
    /// Relationships of a core properties type target outside the package
    /// only: the `Target` of the first.
    External(String),
    /// No relationship of a core properties type is known.
    Absent,
}

/// The core properties part of `package`: the part the first package
/// relationship of a core properties type with a target inside the package
/// names, else the target of the first one outside, else [`Core::Absent`].
///
/// A package relationship of a core properties type whose target is no part
/// of the package (`docProps/missing.xml`) is not among
/// `package.relationships()`: `Package` reports it and does not keep it, and
/// `Package::relationships_known` returns false. Then
/// [`Core::Absent`] can be wrong, and `PackageEdit::add` refuses a link from
/// the package with [`WriteError::RelationshipsUnknown`], so the part is not
/// added.
fn existing<R: Read + Seek>(package: &mut Package<R>) -> Core {
    let relationships: &[Relationship] = package.relationships();
    let mut core = relationships.iter().filter(|relationship| {
        [CORE_PROPERTIES_RELATIONSHIP_TYPE, OLDER_RELATIONSHIP_TYPE]
            .contains(&relationship.rel_type())
    });
    let internal = core
        .clone()
        .find_map(|relationship| match relationship.target() {
            Target::Internal(index) => Some(*index),
            Target::External(_) => None,
        });
    let external = core.find_map(|relationship| match relationship.target() {
        Target::External(target) => Some(target.clone()),
        Target::Internal(_) => None,
    });
    match (internal, external) {
        // `get` returns `None` only for an index outside `Package::parts`,
        // which `Package` does not give in a `Target::Internal`; `Absent` is
        // returned then, so that no `unwrap` is needed.
        (Some(index), _) => (package.parts().get(index))
            .map_or(Core::Absent, |part| Core::Part(part.name().clone())),
        (None, Some(target)) => Core::External(target),
        (None, None) => Core::Absent,
    }
}

/// The new core properties part: the two dates.
struct CoreWriter {
    created: String,
    modified: String,
}

impl PartWriter for CoreWriter {
    fn write(&mut self, out: &mut dyn Write) -> Result<(), WriteError> {
        let Self { created, modified } = self;
        write!(
            out,
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
                "<cp:coreProperties",
                " xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\"",
                " xmlns:dc=\"http://purl.org/dc/elements/1.1/\"",
                " xmlns:dcterms=\"{terms}\"",
                " xmlns:dcmitype=\"http://purl.org/dc/dcmitype/\"",
                " xmlns:xsi=\"{xsi}\">",
                "<dcterms:created xsi:type=\"dcterms:W3CDTF\">{created}</dcterms:created>",
                "<dcterms:modified xsi:type=\"dcterms:W3CDTF\">{modified}</dcterms:modified>",
                "</cp:coreProperties>",
            ),
            terms = TERMS,
            xsi = XSI,
            created = created,
            modified = modified,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
