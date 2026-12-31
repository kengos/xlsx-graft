//! The messages of the refusals about a table, one function for each reason.

use crate::{Echo, OptionalNumber};

pub(super) fn defined_name(hint: &Echo) -> String {
    format!("the defined name is the name of the table `{hint}`, letter case aside")
}

pub(super) fn merged(hint: &Echo) -> String {
    format!("the range overlaps the table `{hint}`, and cells of a table cannot be merged")
}

pub(super) fn header(hint: &Echo) -> String {
    format!(
        "the op would write to the header rows of the table `{hint}`, and Excel repairs a table whose header cell is not the name of its column"
    )
}

pub(super) fn array(hint: &Echo) -> String {
    format!(
        "the rows hold an array formula, or a formula that spills, in a column of the table `{hint}`, and a table holds none"
    )
}

pub(super) fn auto_filter(hint: &Echo) -> String {
    format!(
        "the range of the op overlaps `{hint}`, and the filter of a sheet and a table share no cell"
    )
}

pub(super) fn name_invalid(hint: &Echo) -> String {
    format!("the table name is not one Excel takes ({hint})")
}

pub(super) fn name_taken(hint: &Echo) -> String {
    format!(
        "the table name is the name of the table or the defined name `{hint}`, letter case aside"
    )
}

pub(super) fn overlap(hint: &Echo) -> String {
    format!("the table overlaps the table `{hint}`, and two tables share no cell")
}

pub(super) fn merge(hint: &Echo) -> String {
    format!("the table overlaps the merged range `{hint}`, and cells of a table cannot be merged")
}

pub(super) fn too_many(max: OptionalNumber) -> String {
    format!("the session would add more than {max} tables in all")
}

pub(super) fn columns_too_many(max: OptionalNumber) -> String {
    format!("the tables the session adds would have more than {max} columns in all")
}
