//! [`free_part`]: the name of a part added in a numbered series, such as
//! `xl/worksheets/sheet<N>.xml`.

use super::apply::part_name;
use crate::WriteError;
use std::collections::BTreeSet;
use xlsx_graft_package::PartName;

/// The name `<stem><N>.<extension>` and `N`, `N` the least number from `first`
/// on whose name is free: not in `taken` (as the key of a name), its
/// Relationships part's name not in `taken`, and no name in `taken` below it
/// as a folder (`sheet<N>.xml/...`). The name is added to `taken`.
pub(crate) fn free_part(
    (stem, extension): (&str, &str),
    first: usize,
    taken: &mut BTreeSet<String>,
) -> Result<(PartName, usize), WriteError> {
    // Each name in `taken` rules out at most one number (the one whose part
    // name, Relationships part name or folder it is), so one of these is free.
    let last = first.saturating_add(taken.len());
    let mut found = None;
    for number in first..=last {
        let name = part_name(&format!("{stem}{number}.{extension}"))?;
        let key = name.key().to_owned();
        let folder_prefix = format!("{key}/");
        let in_folder = (taken.range(folder_prefix.clone()..).next())
            .is_some_and(|other| other.starts_with(&folder_prefix));
        let used =
            taken.contains(&key) || taken.contains(name.relationships_part().key()) || in_folder;
        if !used {
            taken.insert(key);
            found = Some((name, number));
            break;
        }
    }
    found.ok_or(WriteError::PartExists {
        name: stem.to_owned(),
    })
}
