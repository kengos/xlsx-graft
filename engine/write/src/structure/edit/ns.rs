//! The namespaces, relationship types and media types `apply` reads and
//! writes and [`NewWorksheet`](crate::sheet::NewWorksheet) writes,
//! Transitional and Strict (ECMA-376-1:2016 §8.1, ECMA-376-4:2016
//! §8.1), and which attribute is an `r:id`. A flavor is an index into each pair: 0 Transitional, 1 Strict.

use xlsx_graft_xml::name::{LocalName, Namespace, ResolveResult};

/// SpreadsheetML.
pub(crate) const MAIN: [&str; 2] = [
    "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
    "http://purl.oclc.org/ooxml/spreadsheetml/main",
];

/// The namespace of `r:id`, and the start of the relationship types.
pub(crate) const RELATIONSHIPS: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "http://purl.oclc.org/ooxml/officeDocument/relationships",
];

/// The relationship type of the app part, from the package.
pub(super) const APP_TYPES: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties",
    "http://purl.oclc.org/ooxml/officeDocument/relationships/extendedProperties",
];

/// The namespace of the app part's elements.
pub(super) const EXTENDED: [&str; 2] = [
    "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties",
    "http://purl.oclc.org/ooxml/officeDocument/extendedProperties",
];

/// The media type of a worksheet part.
pub(super) const WORKSHEET_MEDIA: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";

/// The media type of a pivot cache definition part, lowered as
/// `ContentType::essence` gives it.
pub(crate) const PIVOT_CACHE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotcachedefinition+xml";

/// Whether the namespace is that of the relationships, Transitional or Strict.
pub(crate) fn in_relationships(namespace: &ResolveResult<'_>) -> bool {
    matches!(namespace, ResolveResult::Bound(Namespace(ns)) if RELATIONSHIPS.contains(ns))
}

/// Whether the attribute is an `r:id`: an `id` in the namespace of the
/// relationships, Transitional or Strict, whatever its prefix.
pub(crate) fn is_relationship_id((namespace, name): &(ResolveResult<'_>, LocalName<'_>)) -> bool {
    name.as_ref() == "id" && in_relationships(namespace)
}

/// The flavor of a workbook: 1 for Strict.
pub(crate) fn flavor(strict: bool) -> usize {
    usize::from(strict)
}
