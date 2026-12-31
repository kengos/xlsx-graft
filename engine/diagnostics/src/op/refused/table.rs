//! The messages of the refusals about a table, one function for each reason. A
//! `replaceRows` op names no table and gives no range, so what is said of it is
//! about the table of its sheet.

use crate::{Echo, OptionalNumber};

/// Whether the refused op `op` is a `replaceRows`.
fn replaces_rows(op: &Echo) -> bool {
    op.as_str() == "replaceRows"
}

pub(super) fn defined_name(hint: &Echo) -> String {
    format!("the defined name is the name of the table `{hint}`, letter case aside")
}

pub(super) fn merged(hint: &Echo) -> String {
    format!("the range overlaps the table `{hint}`, and cells of a table cannot be merged")
}

pub(super) fn header(op: &Echo, hint: &Echo) -> String {
    if replaces_rows(op) {
        return format!(
            "`replaceRows` cannot keep the table `{hint}`: it takes rows only for the one table of a sheet, with one header row, no totals row and the cells of the sheet as its data, and the row of its header must hold the name of each of its columns once; the reference page `write-ops-tables` gives every condition"
        );
    }
    format!(
        "the op would write to the header rows of the table `{hint}`, and Excel repairs a table whose header cell is not the name of its column"
    )
}

pub(super) fn array(hint: &Echo) -> String {
    format!(
        "the rows hold an array formula, or a formula that spills, in a column of the table `{hint}`, and a table holds none"
    )
}

pub(super) fn auto_filter(op: &Echo, hint: &Echo) -> String {
    if replaces_rows(op) {
        return format!(
            "the range the table would have overlaps the filter `{hint}` of the sheet, and the filter of a sheet and a table share no cell"
        );
    }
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

pub(super) fn merge(op: &Echo, hint: &Echo) -> String {
    if replaces_rows(op) {
        return format!(
            "the range the table would have overlaps the merged range `{hint}`, and cells of a table cannot be merged"
        );
    }
    format!("the table overlaps the merged range `{hint}`, and cells of a table cannot be merged")
}

pub(super) fn too_many(max: OptionalNumber) -> String {
    format!("the session would add more than {max} tables in all")
}

pub(super) fn columns_too_many(max: OptionalNumber) -> String {
    format!("the tables the session adds would have more than {max} columns in all")
}
