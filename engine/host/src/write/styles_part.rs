//! [`StylesPart`]: the styles part of the workbook while a session adds the
//! cell formats the rows and cells it writes use: read from the workbook, or,
//! for a workbook that has none, made from the built-in one.

use super::report::StylesPartReport;
use super::stop::{Extra, Stop};
use std::collections::BTreeSet;
use std::io::{self, Read, Seek};
use xlsx_graft_diagnostics::{Diagnostics, Location, OpRefusal};
use xlsx_graft_package::{ContentType, Package, PackageError, PartName, Presence};
use xlsx_graft_read::{STYLES, Workbook};
use xlsx_graft_style::{
    BlankStyles, STYLES_CONTENT_TYPE, STYLES_RELATIONSHIP_TYPE, StyleError, StyleKind, StyleLimits,
    StylesEdit,
};
use xlsx_graft_write::{Link, LinkSource, PackageEdit, WriteError, WriteLimits};

/// The name of the styles part a workbook that has none is given, when no
/// part of the package has it already.
const NEW_PART: &str = "/xl/styles.xml";

/// What opening the styles part reads from and reports to: the package, the
/// limits, the diagnostics, and the op that uses the style (for the `Stop`).
pub(super) struct Open<'a, R> {
    pub(super) package: &'a mut Package<R>,
    /// The workbook is Strict.
    pub(super) strict: bool,
    pub(super) limits: &'a WriteLimits,
    pub(super) diagnostics: &'a mut Diagnostics,
    /// The line of the op that uses the style.
    pub(super) line: u64,
    /// The name of the op that uses the style.
    pub(super) op: &'a str,
}

/// The styles part of the workbook, and what it is written as.
pub(super) enum StylesPart {
    /// The part the workbook has, replaced when cell formats were added.
    Existing { edit: StylesEdit, name: PartName },
    /// The part the workbook lacks, added as `name` when cell formats were
    /// added, with a relationship from the workbook part `workbook`.
    Blank {
        styles: BlankStyles,
        workbook: PartName,
        name: PartName,
    },
}

impl<R> Open<'_, R> {
    /// The refusal `reason` of the op, with the workbook's value `hint`.
    fn refuse(&self, reason: OpRefusal, hint: &str) -> Stop {
        Stop::refused(self.line, self.op, "", reason, hint)
    }

    /// What stops the session for the styles part's error `error`: the
    /// diagnostic of a part that cannot be read (located at the part `part`,
    /// when it is one the workbook has) ends the session, a list that would
    /// be too long is a refusal of the op, and any other error is the
    /// engine's failure.
    pub(super) fn style_stop(&mut self, error: StyleError, part: Option<&PartName>) -> Stop {
        self.style_stop_at(error, part, "")
    }

    /// As [`style_stop`](Self::style_stop), with the refusal of a list that
    /// would be too long at `pointer` of the op (`/style` for an overlay).
    pub(super) fn style_stop_at(
        &mut self,
        error: StyleError,
        part: Option<&PartName>,
        pointer: &str,
    ) -> Stop {
        match error {
            StyleError::Invalid(diagnostic) => {
                let location = part.map(|name| Location::default().with_part(name.as_str()));
                self.diagnostics
                    .push_kept(diagnostic, location.unwrap_or_default());
                Stop::Closed
            }
            StyleError::TooMany { kind, limit } => {
                let extra = Extra {
                    max: Some(u64::from(limit)),
                    ..Extra::default()
                };
                let (line, op) = (self.line, self.op);
                let reason = OpRefusal::StyleItemsTooMany;
                Stop::refused_with(line, op, pointer, reason, item(kind), extra)
            }
            StyleError::Io(error) => {
                Stop::io_error(&error, |error| StyleError::Io(error).to_string())
            }
            // The others say a number or a fixed word.
            other => Stop::io(other.to_string()),
        }
    }
}

/// What a list of the styles part holds, as the hint of
/// `style_items_too_many` says it: the name of the list in the styles part's
/// own spelling (`cellFormats`, `fonts`, `fills`, `borders` or
/// `numberFormats`).
fn item(kind: StyleKind) -> &'static str {
    let names = [
        (StyleKind::CellFormat, "cellFormats"),
        (StyleKind::Font, "fonts"),
        (StyleKind::Fill, "fills"),
        (StyleKind::Border, "borders"),
        (StyleKind::NumberFormat, "numberFormats"),
    ];
    let found = names.iter().find(|(known, _)| *known == kind);
    found.map_or("", |(_, name)| name)
}

/// The `Stop` for a failure to read the package.
fn io_failure(PackageError::Io(error): PackageError) -> Stop {
    Stop::io_error(&error, |error| PackageError::Io(error).to_string())
}

/// The content type of the styles part a workbook that has none is given.
fn content_type() -> Option<ContentType> {
    ContentType::parse(STYLES_CONTENT_TYPE)
}

/// The name of the styles part a workbook that has none is given: `/xl/styles.xml`,
/// or, when the package has a part of that name (one the workbook does not
/// relate to as its styles part), `/xl/styles2.xml`, `/xl/styles3.xml` and
/// so on, the first that is not the name of a part of the package and whose
/// Relationships part is not either, letter case aside.
fn new_part_name<R: Read + Seek>(package: &Package<R>) -> Option<PartName> {
    let taken: BTreeSet<String> = (package.parts().iter())
        .map(|part| part.name().as_str().to_ascii_lowercase())
        .collect();
    let candidates =
        std::iter::once(NEW_PART.to_owned()).chain((2..).map(|n| format!("/xl/styles{n}.xml")));
    let mut names = candidates.filter_map(|name| PartName::parse(&name).ok());
    names.find(|name| {
        let rels = name.relationships_part();
        let own = [name.as_str(), rels.as_str()];
        own.iter()
            .all(|own| !taken.contains(&own.to_ascii_lowercase()))
    })
}

/// The name of the part at `index` of the package. A part that is not there
/// ends the session: the workbook part was found by its index.
fn part_name<R: Read + Seek>(package: &Package<R>, index: usize) -> Result<PartName, Stop> {
    let part = package.parts().get(index);
    part.map(|part| part.name().clone()).ok_or(Stop::Closed)
}

impl StylesPart {
    /// Opens the styles part of the workbook: the part its workbook part
    /// relates to, or, when it has none, the built-in one.
    ///
    /// # Errors
    ///
    /// The `Stop` that ends the session: the workbook has no styles part and
    /// is Strict (`styles_missing_strict`), its relationships are not all
    /// known (`relationships_unknown`), the part is not readable or too large
    /// (the diagnostics say why), or it holds more items than the limits
    /// take (`style_items_too_many`).
    pub(super) fn open<R: Read + Seek>(open: &mut Open<'_, R>) -> Result<Self, Stop> {
        let found = Workbook::find(open.package, open.diagnostics);
        let workbook = found.ok_or(Stop::Closed)?;
        let workbook_name = part_name(open.package, workbook.part())?;
        let limits = StyleLimits {
            xml: open.limits.xml,
            ..StyleLimits::default()
        };
        match workbook.related(open.package, &STYLES, open.diagnostics) {
            Presence::Part(index) => Self::read(open, index, &limits),
            Presence::Absent if open.strict => Err(open.refuse(OpRefusal::StylesMissingStrict, "")),
            Presence::Absent => {
                let styles = StylesEdit::blank(&limits).map_err(|e| open.style_stop(e, None))?;
                let name = new_part_name(open.package).ok_or(Stop::Closed)?;
                Ok(Self::Blank {
                    styles,
                    workbook: workbook_name,
                    name,
                })
            }
            Presence::Unknown => {
                let rels = workbook_name.relationships_part();
                Err(open.refuse(OpRefusal::RelationshipsUnknown, rels.as_str()))
            }
        }
    }

    /// Reads the styles part at `index`.
    fn read<R: Read + Seek>(
        open: &mut Open<'_, R>,
        index: usize,
        limits: &StyleLimits,
    ) -> Result<Self, Stop> {
        let name = part_name(open.package, index)?;
        let max = open.limits.xml.max_bytes;
        let read = open.package.read_xml_part(index, max, open.diagnostics);
        let bytes = read.map_err(io_failure)?;
        let bytes = bytes.ok_or(Stop::Closed)?;
        let edit = StylesEdit::read(&bytes, limits).map_err(|e| open.style_stop(e, Some(&name)))?;
        Ok(Self::Existing { edit, name })
    }

    /// The edit that adds the cell formats.
    pub(super) fn edit_mut(&mut self) -> &mut StylesEdit {
        match self {
            Self::Existing { edit, .. } => edit,
            Self::Blank { styles, .. } => styles.edit_mut(),
        }
    }

    /// How many cell formats were added.
    pub(super) fn cell_formats_added(&self) -> u32 {
        match self {
            Self::Existing { edit, .. } => edit.cell_formats_added(),
            Self::Blank { styles, .. } => styles.edit().cell_formats_added(),
        }
    }

    /// The cell formats of the workbook as it is saved. The built-in part is
    /// saved only when a cell format was added to it: until then the workbook
    /// has no styles part, no cell format, and none added, and when it is
    /// saved every cell format it has is one the workbook did not have.
    pub(super) fn report(&self) -> StylesPartReport {
        match self {
            Self::Existing { edit, .. } => StylesPartReport {
                cell_formats: edit.cell_formats(),
                cell_formats_added: edit.cell_formats_added(),
            },
            Self::Blank { styles, .. } if styles.edit().cell_formats_added() > 0 => {
                let cell_formats = styles.edit().cell_formats();
                StylesPartReport {
                    cell_formats,
                    cell_formats_added: cell_formats,
                }
            }
            Self::Blank { .. } => StylesPartReport {
                cell_formats: 0,
                cell_formats_added: 0,
            },
        }
    }

    /// How many cell formats the styles part of the workbook `package` has
    /// (0 when it has none); `None` when the part cannot be read, or the
    /// workbook's relationships to it are not all known. What the read finds
    /// is not reported: the session reports what its ops cause.
    pub(super) fn count<R: Read + Seek>(
        package: &mut Package<R>,
        limits: &WriteLimits,
    ) -> Option<u32> {
        let mut diagnostics = Diagnostics::new();
        let workbook = Workbook::find(package, &mut diagnostics)?;
        match workbook.related(package, &STYLES, &mut diagnostics) {
            Presence::Part(index) => {
                let max = limits.xml.max_bytes;
                let bytes = package.read_xml_part(index, max, &mut diagnostics);
                let style_limits = StyleLimits {
                    xml: limits.xml,
                    ..StyleLimits::default()
                };
                let edit = StylesEdit::read(&bytes.ok()??, &style_limits).ok()?;
                Some(edit.cell_formats())
            }
            Presence::Absent => Some(0),
            Presence::Unknown => None,
        }
    }

    /// Gives `edit` the part: the one the workbook has replaced, or the one it
    /// lacked added.
    ///
    /// # Errors
    ///
    /// The engine's error of replacing or adding the part.
    pub(super) fn write<R: Read + Seek>(
        self,
        edit: &mut PackageEdit<'static, R>,
    ) -> Result<(), WriteError> {
        match self {
            Self::Existing { edit: styles, name } => edit.replace(&name, Box::new(styles)),
            Self::Blank {
                styles,
                workbook,
                name,
            } => {
                let invalid = io::Error::other("the content type of the styles part");
                let kind = content_type().ok_or(invalid)?;
                let link = Link {
                    source: LinkSource::Part(workbook),
                    rel_type: STYLES_RELATIONSHIP_TYPE.to_owned(),
                };
                edit.add(name, kind, Box::new(styles), Some(link)).map(drop)
            }
        }
    }
}

#[cfg(test)]
mod tests;
