//! [`refuse_unstable`]: whether each sheet prefix of a rule formula is read
//! the same however its sheet name is written.

use super::unnamed;
use crate::formula::rule::RuleFormulaError;
use crate::xstring::escaped;
use xlsx_graft_formula::{A1References, Formula, Span, Splice, analyze};

/// The sheet name a formula is tried with. Written without quotes it is read
/// as one word with a word directly before it (`XE0_`) and as part of a
/// number with a number (`1E0`), and after `name:` it makes a range of
/// sheets, so it is read otherwise wherever some sheet name is. That leaves
/// out what follows `#`, where a sheet name such as `CALC` makes an error
/// value (`#CALC!`): [`prepare`](crate::formula::prepare) refuses every
/// `#` that is not part of an error value before this check.
const PROBE: &str = "E0_";

/// Refuses `read`, whose references are `refs`, when the engine would read
/// it otherwise once the rule's sheet is added or a sheet is renamed. Every
/// sheet prefix of `read` is replaced by [`PROBE`]'s, [`PROBE`]'s is put
/// where the rule's sheet is added, and the text made is read once: it must
/// hold one prefix for each of those places, of one sheet of this workbook,
/// with an operand. A quoted sheet name is read the same after any token, so
/// a formula that passes is read alike with any sheet names.
///
/// # Errors
///
/// [`RuleFormulaError::RangeOperator`] when a prefix is then a range of
/// sheets, [`RuleFormulaError::StrayBang`] when the prefixes differ in any
/// other way.
pub(in crate::formula::rule) fn refuse_unstable(
    read: &Formula,
    refs: &A1References,
) -> Result<(), RuleFormulaError> {
    let prefix = format!("{PROBE}!");
    let written = read.facts.sheet_prefixes.iter().map(|one| one.span);
    let mut places: Vec<Span> = written.chain(unnamed(refs)).collect();
    places.sort_by_key(|span| span.start);
    let mut splice = Splice::new(&read.text);
    for span in &places {
        splice.replace(*span, &prefix);
    }
    let tried = analyze(&escaped(&splice.finish()));
    let prefixes = &tried.facts.sheet_prefixes;
    if prefixes.iter().any(|one| one.last.is_some()) {
        return Err(RuleFormulaError::RangeOperator);
    }
    // `book` and `operand` are checked for safety: the checks made before
    // this one refuse a formula that would fail them.
    let same = prefixes.len() == places.len()
        && (prefixes.iter())
            .all(|one| one.first == PROBE && one.book.is_none() && one.operand.is_some());
    same.then_some(()).ok_or(RuleFormulaError::StrayBang)
}
