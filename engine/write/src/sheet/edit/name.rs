//! Which elements of a worksheet `SheetEdit` takes for the ones it knows: by
//! namespace (the main one, Transitional or Strict, markup compatibility, x14
//! or that of `xm`) and local name.

use crate::sheet::WorksheetChild;
use crate::sheet::x14::{X14, XM};
use xlsx_graft_xml::name::{LocalName, Namespace, ResolveResult};

/// SpreadsheetML, Transitional and Strict (ECMA-376-1:2016 §8.1,
/// ECMA-376-4:2016 §8.1).
const MAIN: [&str; 2] = [
    "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
    "http://purl.oclc.org/ooxml/spreadsheetml/main",
];

/// Markup compatibility, the namespace of `mc:AlternateContent`
/// (ECMA-376-3:2015 §10.1).
const MARKUP: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// An element name resolved as the reader resolves one.
pub(in crate::sheet) type Resolved<'a, 'n> = (ResolveResult<'a>, LocalName<'n>);

/// Whether the name is `local` in the main namespace.
pub(in crate::sheet) fn is_main(resolved: &Resolved<'_, '_>, local: &str) -> bool {
    in_main(&resolved.0) && resolved.1.as_ref() == local
}

/// Whether the name is `local` in the x14 namespace.
pub(super) fn is_x14(resolved: &Resolved<'_, '_>, local: &str) -> bool {
    is_in(resolved, X14, local)
}

/// Whether the name is `local` in the namespace of the `xm` prefix.
pub(super) fn is_xm(resolved: &Resolved<'_, '_>, local: &str) -> bool {
    is_in(resolved, XM, local)
}

/// Whether the name is `local` in the namespace `namespace`.
fn is_in(resolved: &Resolved<'_, '_>, namespace: &str, local: &str) -> bool {
    matches!(resolved.0, ResolveResult::Bound(Namespace(ns)) if ns == namespace)
        && resolved.1.as_ref() == local
}

/// Whether the name is `local` in the markup compatibility namespace.
pub(super) fn is_markup(resolved: &Resolved<'_, '_>, local: &str) -> bool {
    is_in(resolved, MARKUP, local)
}

/// The child of a worksheet's root the name is, when it is an element of the
/// main namespace whose local name the schema lists.
pub(super) fn child_kind(resolved: &Resolved<'_, '_>) -> Option<WorksheetChild> {
    let (namespace, name) = resolved;
    in_main(namespace)
        .then(|| WorksheetChild::from_local_name(name.as_ref().as_bytes()))
        .flatten()
}

/// Whether the namespace is the main one.
fn in_main(namespace: &ResolveResult<'_>) -> bool {
    matches!(namespace, ResolveResult::Bound(Namespace(ns)) if MAIN.contains(ns))
}
