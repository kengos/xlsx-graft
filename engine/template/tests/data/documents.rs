//! The documents the cases on limits share, each of a size that is asked for,
//! and the limits with one of them set.

use xlsx_graft_diagnostics::Limit;
use xlsx_graft_template::DataLimits;

/// The default limits, with one of them, `slot`, set to `value`.
pub(super) fn with(slot: fn(&mut DataLimits) -> &mut Limit, value: u64) -> DataLimits {
    let mut limits = DataLimits::default();
    *slot(&mut limits) = Limit::policy_of(value);
    limits
}

/// Params in which `n` lists and mappings nest.
pub(super) fn nested(n: usize) -> String {
    format!("{}1{}", "{\"a\":".repeat(n), "}".repeat(n))
}

/// Params of `n` keys, values, lists and mappings.
pub(super) fn values(n: usize) -> String {
    format!("a: [{}]", vec!["1"; n - 3].join(","))
}

/// Params of `n` keys, values, lists and mappings, nearly all of them behind
/// aliases of one list.
pub(super) fn values_by_aliases(n: usize) -> String {
    // The list and its 1,999 values; besides it, the mapping, its two keys
    // and the list `b`.
    let (list, rest) = (2_000, n - 4 - 2_000);
    let items = [vec!["*x"; rest / list], vec!["1"; rest % list]].concat();
    format!(
        "a: &x [{}]\nb: [{}]\n",
        vec!["1"; list - 1].join(","),
        items.join(",")
    )
}

/// Params whose aliases stand for `n` values.
pub(super) fn aliases(n: usize) -> String {
    format!("a: &x 1\nb: [{}]", vec!["*x"; n].join(", "))
}

/// Definitions whose fields nest `n` deep.
pub(super) fn fields_nested(n: usize) -> String {
    format!(
        "type: object\nproperties:\n  a: {}{{ type: string }}{}\n",
        "{ type: array, items: ".repeat(n - 1),
        " }".repeat(n - 1)
    )
}

/// Definitions of `n` fields.
pub(super) fn fields(n: usize) -> String {
    let fields: Vec<String> = (0..n)
        .map(|i| format!("  f{i}: {{ type: string }}\n"))
        .collect();
    format!("type: object\nproperties:\n{}", fields.concat())
}

/// Definitions of a field with an `enum` of `n` values.
pub(super) fn enum_of(n: usize) -> String {
    let values: Vec<String> = (0..n).map(|i| format!("v{i}")).collect();
    format!(
        "type: object\nproperties:\n  a: {{ type: string, enum: [{}] }}\n",
        values.join(", ")
    )
}

/// Definitions of a field with `n` formats.
pub(super) fn formats(n: usize) -> String {
    let formats: Vec<String> = (0..n).map(|i| format!("{{ id: f{i} }}")).collect();
    format!(
        "type: object\nproperties:\n  a: {{ type: number, displayFormats: [{}] }}\n",
        formats.join(", ")
    )
}

/// Definitions of a field whose path is `n` characters, not `n` bytes.
pub(super) fn path_of(n: usize) -> String {
    format!(
        "type: object\nproperties:\n  {}: {{ type: string }}\n",
        "名".repeat(n)
    )
}
