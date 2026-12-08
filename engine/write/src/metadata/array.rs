//! [`DynamicArray`]: the metadata a dynamic array's cell refers to, read from
//! a package ([`DynamicArray::open`]) and then written into an edit of it
//! ([`DynamicArray::apply`]), so the `cm` number is known before the edit
//! exists.

use super::blank::Blank;
use super::insert::Insert;
use super::scan::{Found, Plan, scan};
use super::{KINDS, MEDIA, NEW_PART, built};
use crate::structure::model::Workbook;
use crate::{Link, LinkSource, PackageEdit, WriteError, WriteLimits};
use std::io::{BufReader, Read, Seek};
use std::num::NonZeroU32;
use xlsx_graft_diagnostics::Diagnostics;
use xlsx_graft_package::{ContentType, Package, PartName, Relationship, Target};
use xlsx_graft_xml::{XmlStreamError, XmlStreamReader};

/// What [`DynamicArray::apply`] writes into the edit.
#[derive(Debug)]
enum Step {
    /// The part holds everything a dynamic array's cell needs: nothing is
    /// written.
    Nothing,
    /// The workbook has no metadata part: `metadata.xml` is added in the
    /// folder of the workbook part `book`, in the Strict namespace when
    /// `strict`.
    Add { book: PartName, strict: bool },
    /// The part `name` lacks something: it is written again with `plan`.
    Rewrite {
        name: PartName,
        plan: Plan,
        limits: WriteLimits,
    },
}

/// The metadata a workbook's dynamic array cells refer to with their `cm`
/// attribute (ECMA-376-1:2016 §18.9): the number to write as `cm`, and what
/// the part needs to hold for that number to mean a dynamic array. Made by
/// [`DynamicArray::open`] from the package, written by
/// [`DynamicArray::apply`] into an edit of it. See [`dynamic_array`]
/// (`super::dynamic_array`) for the rules of the number and of what is added.
#[derive(Debug)]
pub struct DynamicArray {
    number: NonZeroU32,
    step: Step,
}

impl DynamicArray {
    /// Reads the workbook and its metadata part from `package`, and plans
    /// what [`DynamicArray::apply`] writes. Nothing in the package changes.
    ///
    /// `Ok(None)` when [`Workbook::read`] gives `None`: the workbook cannot
    /// be read whole, and the problem is in `diagnostics`.
    ///
    /// # Errors
    ///
    /// [`WriteError::MetadataUnreadable`] as [`dynamic_array`]
    /// (`super::dynamic_array`) gives it, [`WriteError::PartExists`] when the
    /// name of the part to add cannot be made, and [`WriteError::Io`] for a
    /// failure of the host.
    pub fn open<R: Read + Seek>(
        package: &mut Package<R>,
        limits: &WriteLimits,
        diagnostics: &mut Diagnostics,
    ) -> Result<Option<Self>, WriteError> {
        let Some(workbook) = Workbook::read(package, limits, diagnostics)? else {
            return Ok(None);
        };
        let opened = match target(package, &workbook)? {
            Some((index, name)) => rewrite(package, index, name, limits)?,
            None => add(package, &workbook)?,
        };
        Ok(Some(opened))
    }

    /// The number to write as the `cm` of the cell of every dynamic array
    /// formula of the workbook, counted from 1.
    #[must_use]
    pub fn number(&self) -> NonZeroU32 {
        self.number
    }

    /// Adds the part, or has `edit` write it again, when the workbook lacked
    /// something. The part is written when [`PackageEdit::finish`] runs.
    ///
    /// # Errors
    ///
    /// The errors of [`PackageEdit::add`] for the part added, and of
    /// [`PackageEdit::replace`], such as [`WriteError::PartMissing`] when the
    /// edit removed the part.
    pub fn apply<R: Read + Seek>(self, edit: &mut PackageEdit<'_, R>) -> Result<(), WriteError> {
        match self.step {
            Step::Nothing => Ok(()),
            Step::Rewrite { name, plan, limits } => {
                edit.replace(&name, Box::new(Insert { plan, limits }))
            }
            Step::Add { book, strict } => put(edit, &book, strict),
        }
    }
}

/// The part the workbook's first `sheetMetadata` relationship targets inside
/// the package, as its index in `Package::parts` and its name; `None` when
/// there is no such relationship.
///
/// # Errors
///
/// [`WriteError::MetadataUnreadable`] when the relationships of the type
/// target outside the package only.
fn target<R: Read + Seek>(
    package: &Package<R>,
    workbook: &Workbook,
) -> Result<Option<(usize, PartName)>, WriteError> {
    let parts = package.parts();
    let of_kind: Vec<&Relationship> = (workbook.relationships().iter())
        .filter(|relationship| KINDS.contains(&relationship.rel_type()))
        .collect();
    let internal = of_kind
        .iter()
        .find_map(|relationship| match relationship.target() {
            Target::Internal(index) => parts.get(*index).map(|part| (*index, part.name().clone())),
            Target::External(_) => None,
        });
    let external = of_kind
        .iter()
        .find_map(|relationship| match relationship.target() {
            Target::External(target) => Some(target.clone()),
            Target::Internal(_) => None,
        });
    match (internal, external) {
        (Some(found), _) => Ok(Some(found)),
        (None, Some(name)) => Err(WriteError::MetadataUnreadable { name }),
        (None, None) => Ok(None),
    }
}

/// Reads the part `name` (the entry `index`) and plans to write it again when
/// it lacks something. The number is the one of the cell's `bk`.
fn rewrite<R: Read + Seek>(
    package: &mut Package<R>,
    index: usize,
    name: PartName,
    limits: &WriteLimits,
) -> Result<DynamicArray, WriteError> {
    let found = read(package, index, limits)?;
    let found = found.ok_or_else(|| WriteError::MetadataUnreadable {
        name: name.to_string(),
    })?;
    let step = match found.plan {
        Some(plan) => Step::Rewrite {
            name,
            plan,
            limits: *limits,
        },
        None => Step::Nothing,
    };
    Ok(DynamicArray {
        number: found.number,
        step,
    })
}

/// What the part at `index` of `package` holds, read to its end as a stream.
/// `None` when it cannot be read as a metadata part: its XML is refused, its
/// root is not `metadata`, a number would pass 2147483647, or its zip entry
/// is damaged (the diagnostic the zip reader pushes for that is not kept).
///
/// # Errors
///
/// [`WriteError::Io`] for a failure of the host.
fn read<R: Read + Seek>(
    package: &mut Package<R>,
    index: usize,
    limits: &WriteLimits,
) -> Result<Option<Found>, WriteError> {
    let mut diagnostics = Diagnostics::new();
    let Some(entry) = package.open_part(index, &mut diagnostics)? else {
        return Ok(None);
    };
    let mut reader = XmlStreamReader::new(BufReader::new(entry), &limits.xml);
    let scanned = scan(&mut reader);
    let stopped = reader.get_ref().get_ref().is_stopped();
    let error = match scanned {
        Ok(found) => return Ok(found),
        Err(XmlStreamError::Invalid(_)) => return Ok(None),
        Err(error) => error,
    };
    // The zip reader stopped the entry (`is_stopped`), so the error is the
    // entry's, not the host's; any other error is the host's.
    if stopped { Ok(None) } else { Err(error.into()) }
}

/// Plans to add `metadata.xml` in the folder of the workbook part. The number
/// is 1, the number of the cell's `bk` in the part.
fn add<R: Read + Seek>(
    package: &Package<R>,
    workbook: &Workbook,
) -> Result<DynamicArray, WriteError> {
    let book = (package.parts().get(workbook.part())).map(|part| part.name().clone());
    let book = built(book.ok_or(()), NEW_PART)?;
    Ok(DynamicArray {
        number: NonZeroU32::MIN,
        step: Step::Add {
            book,
            strict: workbook.strict(),
        },
    })
}

/// Adds `metadata.xml` in the folder of the workbook part `book`, with a
/// relationship to it from the workbook part, of the Strict flavor when
/// `strict`.
fn put<R: Read + Seek>(
    edit: &mut PackageEdit<'_, R>,
    book: &PartName,
    strict: bool,
) -> Result<(), WriteError> {
    let folder = (book.as_str().rsplit_once('/')).map_or("", |(folder, _)| folder);
    let path = format!("{folder}/{NEW_PART}");
    let name = built(PartName::parse(&path), &path)?;
    let media = built(ContentType::parse(MEDIA).ok_or(()), MEDIA)?;
    let [transitional, strict_kind] = KINDS;
    let link = Link {
        source: LinkSource::Part(book.clone()),
        rel_type: (if strict { strict_kind } else { transitional }).to_owned(),
    };
    edit.add(name, media, Box::new(Blank { strict }), Some(link))
        .map(|_| ())
}
