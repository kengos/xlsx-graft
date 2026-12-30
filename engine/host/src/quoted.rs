//! A name of the workbook as a result quotes it.

use xlsx_graft_diagnostics::Echo;

/// `name` as an [`Echo`] writes it (control characters, bidirectional
/// formatting characters and the other characters an `Echo` removes left
/// out, cut to 200 characters with `…`), and whether that differs from
/// `name`.
pub(crate) fn quoted(name: &str) -> (String, bool) {
    let text = Echo::new(name).as_str().to_owned();
    let tidied = text != name;
    (text, tidied)
}
