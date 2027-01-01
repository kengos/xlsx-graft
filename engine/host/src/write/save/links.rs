//! The links that `hyperlink` ops added, each given to the worksheet of its
//! sheet with the relationship it needs, once the sheet ops are applied and the
//! sheets added have their parts.

use super::super::book::SheetPlace;
use super::super::links::WrittenLink;
use super::tables::AddedParts;
use std::io::{Read, Seek};
use xlsx_graft_package::PartName;
use xlsx_graft_write::sheet::{Hyperlink, SheetEdit};
use xlsx_graft_write::{LinkSource, PackageEdit, WriteError};

/// Gives each sheet of `links` its links, in their order, and adds to `edit` the
/// relationships of those that go to a URL, of the type of a workbook that is
/// `strict`. The part of a sheet the session added is in `added`, and the edit
/// of a worksheet the workbook had in `sheet_edits`.
///
/// # Errors
///
/// [`WriteError::PartMissing`] for a sheet that is in neither, and the error of a
/// relationship added.
pub(super) fn add_links<R: Read + Seek>(
    links: Vec<(SheetPlace, Vec<WrittenLink>)>,
    strict: bool,
    added: &AddedParts,
    sheet_edits: &mut [SheetEdit],
    edit: &mut PackageEdit<'static, R>,
) -> Result<(), WriteError> {
    for (place, links) in links {
        match place {
            SheetPlace::Added(name, shared) => {
                let part = added.get(&name);
                let part = part.ok_or(WriteError::PartMissing { name })?;
                shared.borrow_mut().hyperlinks = linked(links, strict, part, edit)?;
            }
            SheetPlace::Existing(index, part) => {
                let links = linked(links, strict, &part, edit)?;
                let name = part.to_string();
                let sheet = sheet_edits.get_mut(index);
                let sheet = sheet.ok_or(WriteError::PartMissing { name })?;
                (links.into_iter()).for_each(|link| sheet.add_hyperlink(link));
            }
        }
    }
    Ok(())
}

/// The elements of `links`, each with the `Id` of the relationship of the
/// worksheet `part` it needs, which is added to `edit`.
fn linked<R: Read + Seek>(
    links: Vec<WrittenLink>,
    strict: bool,
    part: &PartName,
    edit: &mut PackageEdit<'static, R>,
) -> Result<Vec<Hyperlink>, WriteError> {
    let mut with_id = |link: WrittenLink| {
        let WrittenLink {
            mut element,
            target,
        } = link;
        if let Some(target) = target {
            let source = LinkSource::Part(part.clone());
            let rel_type = Hyperlink::relationship_type(strict);
            element.relationship_id = Some(edit.link_external(source, rel_type, target)?);
        }
        Ok(element)
    };
    links.into_iter().map(&mut with_id).collect()
}
