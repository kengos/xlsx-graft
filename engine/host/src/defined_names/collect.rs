//! [`Collector`]: decides, for one definition at a time, whether the list
//! holds it, and holds the list to its limits.

use super::{DefinedNames, DefinedNamesRequest, ListedName, NameText};
use crate::formula::StatedFormula;
use crate::quoted::quoted;
use crate::sheets::SheetList;
use std::ops::ControlFlow;
use xlsx_graft_read::{DefinedName, NameScope, Sheet};

/// The most definitions listed.
const MAX_NAMES: usize = 10_000;
/// The most characters of formulas returned, over all definitions.
const MAX_FORMULA_CHARS: usize = 1_000_000;
/// The most characters of sheet names returned as scopes, over all
/// definitions: the reader does not check how long a sheet's name is, and
/// every definition of a sheet repeats it.
const MAX_SCOPE_CHARS: usize = 1_000_000;
/// The most UTF-16 code units of a name Excel accepts.
const MAX_NAME_UNITS: usize = 255;

/// The list being made.
pub(super) struct Collector {
    text: NameText,
    /// The requested name, written as `text` says, in lower case.
    wanted: Option<String>,
    /// The sheets, their names written as `text` says.
    sheets: SheetList,
    list: DefinedNames,
    formula_chars: usize,
    scope_chars: usize,
}

impl Collector {
    /// An empty list of what `request` asks of a workbook of `sheets`.
    pub(super) fn new(request: &DefinedNamesRequest<'_>, sheets: &[Sheet]) -> Self {
        let text = request.text;
        Self {
            text,
            wanted: (request.name).map(|name| written(name, text).0.to_lowercase()),
            sheets: match text {
                NameText::Exact => SheetList::of(sheets),
                NameText::Quoted => SheetList::quoted(sheets),
            },
            list: DefinedNames::default(),
            formula_chars: 0,
            scope_chars: 0,
        }
    }

    /// Adds `defined` to the list when the list may hold it. Breaks when no
    /// later definition can be added.
    pub(super) fn take(&mut self, defined: DefinedName) -> ControlFlow<()> {
        let (name, name_tidied) = written(&defined.name, self.text);
        if (self.wanted.as_ref()).is_some_and(|wanted| *wanted != name.to_lowercase()) {
            return ControlFlow::Continue(());
        }
        let sheet_index = match defined.scope {
            NameScope::Book => Some(None),
            NameScope::Sheet(index) => Some(Some(index)),
            NameScope::Unreadable => None,
        };
        let fits = defined.name.encode_utf16().count() <= MAX_NAME_UNITS;
        let (Some(sheet_index), Some(formula), true) = (sheet_index, defined.formula, fits) else {
            self.list.truncated = true;
            return ControlFlow::Continue(());
        };
        if self.list.defined_names.len() >= MAX_NAMES {
            return self.full();
        }
        let formula = StatedFormula::of(formula);
        self.formula_chars = self.formula_chars.saturating_add(formula.chars());
        if self.formula_chars > MAX_FORMULA_CHARS {
            return self.full();
        }
        let sheet = sheet_index
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| self.sheets.sheets.get(index));
        let scope_chars = sheet.map_or(0, |sheet| sheet.name.chars().count());
        self.scope_chars = self.scope_chars.saturating_add(scope_chars);
        if self.scope_chars > MAX_SCOPE_CHARS {
            return self.full();
        }
        self.list.defined_names.push(ListedName {
            name,
            name_tidied,
            scope: sheet.map(|sheet| sheet.name.clone()),
            scope_tidied: sheet.is_some_and(|sheet| sheet.name_tidied),
            sheet_index,
            formula,
            hidden: defined.hidden,
        });
        ControlFlow::Continue(())
    }

    /// Marks the list as cut at a limit and stops the reading.
    fn full(&mut self) -> ControlFlow<()> {
        self.list.truncated = true;
        ControlFlow::Break(())
    }

    /// The list of the definitions taken.
    pub(super) fn finish(self) -> DefinedNames {
        self.list
    }
}

/// `name` as `text` writes it, and whether that differs from `name`.
fn written(name: &str, text: NameText) -> (String, bool) {
    match text {
        NameText::Exact => (name.to_owned(), false),
        NameText::Quoted => quoted(name),
    }
}
