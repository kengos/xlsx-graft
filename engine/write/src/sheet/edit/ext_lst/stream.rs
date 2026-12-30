//! Writes an `extLst` with the lists the calls changed: an `ext` of such a
//! kind is written with its list, a new `ext` is added for a kind the part
//! lacks, and an `ext` or `extLst` left with nothing is not written. An
//! `mc:AlternateContent` that is a child of the `extLst` or of such an `ext`
//! is refused when it holds such an `ext` or list: writing the part would
//! leave it beside the one written.

use super::ExtEdit;
use crate::error::WriteError;
use crate::sheet::edit::apply::Rw;
use crate::sheet::edit::name::{Resolved, is_main, is_markup, is_x14};
use crate::sheet::edit::refuse::refuse_named;
use crate::sheet::edit::rule_list::{self, AddedForm};
use crate::sheet::edit::tag::{attribute, name_of, prefix_of, write_end};
use crate::sheet::x14::{DECLARATIONS, X14, XM, open_ext};
use std::io::Write;
use xlsx_graft_xml::events::{BytesStart, Event};

/// Whether an `ext` of the kind of `edit`, which has one in the part, is left
/// with nothing.
fn left_out(edit: &ExtEdit<'_>) -> bool {
    edit.rules.count() == 0 && !edit.others
}

/// How the rules added are written into a list: with the declarations of
/// `x14` and `xm` unless both prefixes are bound to their namespaces where the
/// list is.
fn form(rw: &Rw<'_>, edit: &ExtEdit<'_>) -> AddedForm<'static> {
    let bound = rw.resolve_prefix("x14") == Some(X14) && rw.resolve_prefix("xm") == Some(XM);
    if bound {
        AddedForm::AS_HELD
    } else {
        AddedForm {
            name_length: "x14:".len() + edit.of.item.len(),
            declarations: DECLARATIONS,
        }
    }
}

/// Writes a new list of the rules of `edit`, which has a rule, with
/// `declarations` on it.
fn write_list(
    out: &mut dyn Write,
    edit: &mut ExtEdit<'_>,
    declarations: &str,
) -> Result<(), WriteError> {
    let (list, count) = (edit.of.list, edit.rules.count());
    write!(out, "<x14:{list}{declarations} count=\"{count}\">")?;
    edit.rules.write_added(out, AddedForm::AS_HELD)?;
    write!(out, "</x14:{list}>")?;
    Ok(())
}

/// Writes a new `ext`, `prefix` before its name, around the list of `edit`,
/// which has a rule.
fn write_ext(out: &mut dyn Write, prefix: &str, edit: &mut ExtEdit<'_>) -> Result<(), WriteError> {
    open_ext(out, prefix, edit.of.uri)?;
    write_list(out, edit, "")?;
    write!(out, "</{prefix}ext>")?;
    Ok(())
}

/// Writes a new `extLst`, `prefix` before the names of the main namespace,
/// for a part that has none; every list of `edits` has a rule.
///
/// # Errors
///
/// As [`stream`].
pub(in crate::sheet::edit) fn write_new(
    out: &mut dyn Write,
    prefix: &str,
    edits: &mut [ExtEdit<'_>],
) -> Result<(), WriteError> {
    write!(out, "<{prefix}extLst>")?;
    for edit in edits {
        write_ext(out, prefix, edit)?;
    }
    write!(out, "</{prefix}extLst>")?;
    Ok(())
}

/// Writes the `ext` `start` of the part (`opened`: it has an end tag) of the
/// kind of `edit`, with its list changed.
fn stream_ext(
    rw: &mut Rw<'_>,
    edit: &mut ExtEdit<'_>,
    (start, opened): (BytesStart<'static>, bool),
) -> Result<(), WriteError> {
    let name = name_of(&start);
    rw.write(Event::Start(start))?;
    let mut found = false;
    let mut buf = Vec::new();
    while opened && let Some(event) = rw.next(&mut buf)? {
        let offset = rw.offset();
        let (child, child_opened) = match event {
            Event::Start(child) => (child, true),
            Event::Empty(child) => (child, false),
            Event::End(end) => {
                if !found {
                    write_list(rw.output_mut(), edit, DECLARATIONS)?;
                }
                rw.write(Event::End(end))?;
                return Ok(());
            }
            other => {
                rw.write(other)?;
                continue;
            }
        };
        if is_x14(&rw.resolve_element(child.name()), edit.of.list) {
            if found {
                return Err(refuse_named(offset, edit.of.list));
            }
            found = true;
            let added = form(rw, edit);
            let item = edit.of.item;
            let is_item = |name: &Resolved<'_, '_>| is_x14(name, item);
            let of = (edit.of.list, is_item);
            edit.rules
                .stream(rw, of, (child.into_owned(), child_opened), added)?;
        } else {
            let list = edit.of.list;
            let is_list = |rw: &Rw<'_>, inner: &BytesStart<'_>| {
                is_x14(&rw.resolve_element(inner.name()), list)
            };
            copy_child(rw, (child.into_owned(), child_opened), (list, is_list))?;
        }
    }
    // An `ext` with no end tag: it has no list.
    write_list(rw.output_mut(), edit, DECLARATIONS)?;
    write_end(rw, &name)
}

/// Writes the element `child` (`opened`: it has an end tag) as it is.
///
/// # Errors
///
/// The error of the reader or the writer; [`WriteError::Invalid`], naming
/// `name`, when `child` is an `mc:AlternateContent` with an element inside it
/// for which `holds` is true.
fn copy_child(
    rw: &mut Rw<'_>,
    (child, opened): (BytesStart<'static>, bool),
    (name, holds): (&str, impl Fn(&Rw<'_>, &BytesStart<'_>) -> bool),
) -> Result<(), WriteError> {
    let offset = rw.offset();
    let wrapper = is_markup(&rw.resolve_element(child.name()), "AlternateContent");
    let event = if opened {
        Event::Start(child)
    } else {
        Event::Empty(child)
    };
    rw.write(event)?;
    let mut depth = usize::from(opened);
    let mut buf = Vec::new();
    while depth > 0
        && let Some(event) = rw.next(&mut buf)?
    {
        if let Event::Start(inner) | Event::Empty(inner) = &event
            && wrapper
            && holds(rw, inner)
        {
            return Err(refuse_named(offset, name));
        }
        depth = match &event {
            Event::Start(_) => depth.saturating_add(1),
            Event::End(_) => depth.saturating_sub(1),
            _ => depth,
        };
        rw.write(event)?;
    }
    Ok(())
}

/// The position of the edit whose `ext` the element `child` is.
fn kind_of(rw: &Rw<'_>, child: &BytesStart<'_>, edits: &[ExtEdit<'_>]) -> Option<usize> {
    let uri = attribute(child, "uri")?;
    let is_ext = is_main(&rw.resolve_element(child.name()), "ext");
    edits.iter().position(|edit| is_ext && edit.of.uri == uri)
}

/// Writes the `extLst` `start` of the part (`opened`: it has an end tag),
/// whose `exts` child elements the scan counted, with the lists of `edits`,
/// each a list a call changed (so a list whose kind has no `ext` or no list in
/// the part has a rule).
///
/// # Errors
///
/// The error of the reader or the writer; [`WriteError::Invalid`] for a second
/// `ext` of a kind of `edits`, a second list in one, and an
/// `mc:AlternateContent` that the module refuses; [`WriteError::Spool`] when
/// the scratch storage cannot be read.
pub(in crate::sheet::edit) fn stream(
    rw: &mut Rw<'_>,
    exts: usize,
    edits: &mut [ExtEdit<'_>],
    (start, opened): (BytesStart<'static>, bool),
) -> Result<(), WriteError> {
    let empty = edits.iter().all(|edit| edit.rules.count() == 0);
    if empty && edits.iter().filter(|edit| left_out(edit)).count() == exts {
        return leave_out(rw, edits, opened);
    }
    let name = name_of(&start);
    let prefix = prefix_of(&start);
    rw.write(Event::Start(start))?;
    let mut seen = vec![false; edits.len()];
    let mut buf = Vec::new();
    while opened && let Some(event) = rw.next(&mut buf)? {
        let offset = rw.offset();
        let (child, child_opened) = match event {
            Event::Start(child) => (child, true),
            Event::Empty(child) => (child, false),
            Event::End(end) => {
                write_missing(rw.output_mut(), &prefix, edits, &seen)?;
                rw.write(Event::End(end))?;
                return Ok(());
            }
            other => {
                rw.write(other)?;
                continue;
            }
        };
        let at = kind_of(rw, &child, edits);
        let Some((edit, seen)) = at.and_then(|at| edits.get_mut(at).zip(seen.get_mut(at))) else {
            let is_ext = |rw: &Rw<'_>, inner: &BytesStart<'_>| kind_of(rw, inner, edits).is_some();
            copy_child(rw, (child.into_owned(), child_opened), ("ext", is_ext))?;
            continue;
        };
        if std::mem::replace(seen, true) {
            return Err(refuse_named(offset, "ext"));
        }
        if left_out(edit) {
            leave_out_ext(rw, edit.of.list, child_opened)?;
        } else {
            stream_ext(rw, edit, (child.into_owned(), child_opened))?;
        }
    }
    // An `extLst` with no end tag.
    write_missing(rw.output_mut(), &prefix, edits, &seen)?;
    write_end(rw, &name)
}

/// Reads the `extLst` whose start was read (`opened`: it has an end tag) and
/// writes nothing: each child element is the `ext` of a kind of `edits`, and a
/// second list in one is refused.
fn leave_out(rw: &mut Rw<'_>, edits: &[ExtEdit<'_>], opened: bool) -> Result<(), WriteError> {
    let mut buf = Vec::new();
    while opened && let Some(event) = rw.next(&mut buf)? {
        match event {
            Event::Start(child) => {
                let edit = kind_of(rw, &child, edits).and_then(|at| edits.get(at));
                leave_out_ext(rw, edit.map_or("", |edit| edit.of.list), true)?;
            }
            Event::End(_) => break,
            _ => {}
        }
    }
    Ok(())
}

/// Reads an `ext` whose start tag was read (`opened`: it has an end tag) and
/// writes nothing. Each child element of an `ext` left out is a `list`; a
/// second one is refused, as is what [`rule_list::leave_out`] refuses.
fn leave_out_ext(rw: &mut Rw<'_>, list: &str, opened: bool) -> Result<(), WriteError> {
    let mut found = false;
    let mut buf = Vec::new();
    while opened && let Some(event) = rw.next(&mut buf)? {
        let offset = rw.offset();
        let opened = match event {
            Event::Start(_) => true,
            Event::Empty(_) => false,
            Event::End(_) => break,
            _ => continue,
        };
        if std::mem::replace(&mut found, true) {
            return Err(refuse_named(offset, list));
        }
        rule_list::leave_out(rw, list, opened)?;
    }
    Ok(())
}

/// Writes a new `ext` for each edit of which none was `seen`.
fn write_missing(
    out: &mut dyn Write,
    prefix: &str,
    edits: &mut [ExtEdit<'_>],
    seen: &[bool],
) -> Result<(), WriteError> {
    for (edit, _) in edits.iter_mut().zip(seen).filter(|(_, seen)| !**seen) {
        write_ext(out, prefix, edit)?;
    }
    Ok(())
}
