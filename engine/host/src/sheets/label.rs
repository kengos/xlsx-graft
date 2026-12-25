//! The words a view writes for a sheet's kind and state.

use xlsx_graft_read::{Sheet, SheetKind, SheetState};

/// `worksheet`, `chartsheet`, `dialogsheet`, `macrosheet`, or `unknown` when
/// the part of `sheet` is not known.
pub(crate) fn kind(sheet: &Sheet) -> &'static str {
    match sheet.part().map(|part| part.kind()) {
        Some(SheetKind::Worksheet) => "worksheet",
        Some(SheetKind::Chartsheet) => "chartsheet",
        Some(SheetKind::Dialogsheet) => "dialogsheet",
        Some(SheetKind::Macrosheet) => "macrosheet",
        None => "unknown",
    }
}

/// `visible`, `hidden` or `veryHidden`.
pub(crate) fn state(sheet: &Sheet) -> &'static str {
    match sheet.state() {
        SheetState::Visible => "visible",
        SheetState::Hidden => "hidden",
        SheetState::VeryHidden => "veryHidden",
    }
}
