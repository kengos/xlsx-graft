//! How the elements an edit adds write their `r:id`: the prefix that the part
//! binds to the namespace of the relationships, or one they declare.

use super::apply::Rw;
use super::name::is_strict;
use super::tag::attribute;
use crate::sheet::id_prefix::IdPrefix;
use crate::structure::{RELATIONSHIPS, flavor};
use std::borrow::Cow;
use xlsx_graft_xml::events::BytesStart;

/// The namespace of the relationships of the flavor (Transitional or Strict)
/// `element`, an element of the main namespace, is in.
fn namespace(rw: &Rw<'_>, element: &BytesStart<'_>) -> &'static str {
    let strict = is_strict(&rw.resolve_element(element.name()));
    RELATIONSHIPS.get(flavor(strict)).copied().unwrap_or("")
}

/// The prefix `root`, the root of the part, binds to the namespace of the
/// relationships of its flavor, or one that each element declares when it binds
/// none.
pub(super) fn of_root(rw: &Rw<'_>, root: &BytesStart<'_>) -> IdPrefix {
    let namespace = namespace(rw, root);
    let keys: Vec<String> = (root.attributes().flatten())
        .map(|attribute| attribute.key.as_ref().to_owned())
        .collect();
    let bound = (keys.iter()).find_map(|key| {
        let prefix = key.strip_prefix("xmlns:")?;
        (attribute(root, key).as_deref() == Some(namespace)).then(|| prefix.to_owned())
    });
    bound.map_or(IdPrefix::Declared(namespace), IdPrefix::Bound)
}

/// `id`, the prefix the root binds, for the children of the child `start` of
/// the root, whose start tag may give that prefix another namespace: then each
/// of them declares its own.
pub(super) fn inside<'a>(
    rw: &Rw<'_>,
    start: &BytesStart<'_>,
    id: &'a IdPrefix,
) -> Cow<'a, IdPrefix> {
    match id {
        IdPrefix::Bound(prefix) if attribute(start, &format!("xmlns:{prefix}")).is_some() => {
            Cow::Owned(IdPrefix::Declared(namespace(rw, start)))
        }
        _ => Cow::Borrowed(id),
    }
}
