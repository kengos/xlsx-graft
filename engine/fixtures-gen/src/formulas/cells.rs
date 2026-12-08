//! The twelve formulas `formulas` writes in each workbook, in `AA2000` to
//! `AA2011` of the first worksheet, with the value each is given as its cached
//! value and the value Excel for Mac is expected to show for it.

use xlsx_graft_cell::{ErrorValue, FormulaResult};

/// How a formula's result is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    /// An ordinary formula, written in its cell alone.
    Plain,
    /// A formula that may spill, written as a dynamic array formula (with the
    /// `cm` of the workbook's metadata part) when `prepare` says it spills;
    /// the last cell of the range its result fills.
    Spill(&'static str),
    /// An array formula (`t="array"` with no `cm`); the last cell of its
    /// range.
    Array(&'static str),
}

/// A formula to write: the cell, the formula as `prepare` takes it, its
/// shape and the cached value to give it.
pub(super) struct Entry {
    /// The cell the formula is written in.
    pub(super) at: &'static str,
    /// The formula in the input form of `xlsx_graft_write::formula::prepare`:
    /// English names, no leading `=`, no prefixes.
    pub(super) formula: &'static str,
    /// How the result is laid out.
    pub(super) shape: Shape,
    /// The cached value, `None` for a formula written with no `<v>`.
    pub(super) result: Option<FormulaResult<'static>>,
}

/// The formulas, in the order of their cells. What Excel for Mac shows:
/// `AA2000` 1 2 3, `AA2001` 2, `AA2002` 3, `AA2003` 3 2 1, `AA2004` 6,
/// `AA2005` 2, `AA2006` 5, `AA2007` TRUE, `AA2008` ab, `AA2009` #N/A,
/// `AA2010` 2 4 6, `AA2011` 6.
pub(super) const ENTRIES: [Entry; 12] = [
    Entry {
        at: "AA2000",
        formula: "SEQUENCE(1,3)",
        shape: Shape::Spill("AC2000"),
        result: Some(FormulaResult::Number(1.0)),
    },
    Entry {
        at: "AA2001",
        formula: "XLOOKUP(2,AA2000:AC2000,AA2000:AC2000)",
        shape: Shape::Plain,
        result: Some(FormulaResult::Number(2.0)),
    },
    Entry {
        at: "AA2002",
        formula: "XMATCH(3,AA2000:AC2000)",
        shape: Shape::Plain,
        result: None,
    },
    Entry {
        at: "AA2003",
        formula: "SORT(AA2000:AC2000,,-1,TRUE)",
        shape: Shape::Spill("AC2003"),
        result: Some(FormulaResult::Number(3.0)),
    },
    Entry {
        at: "AA2004",
        formula: "LET(x,2,x*3)",
        shape: Shape::Plain,
        result: Some(FormulaResult::Number(6.0)),
    },
    Entry {
        at: "AA2005",
        formula: "LAMBDA(x,x+1)(1)",
        shape: Shape::Spill("AA2005"),
        result: Some(FormulaResult::Number(2.0)),
    },
    Entry {
        at: "AA2006",
        formula: "LAMBDA(x,[y],IF(ISOMITTED(y),x,x+y))(5)",
        shape: Shape::Spill("AA2006"),
        result: Some(FormulaResult::Number(5.0)),
    },
    Entry {
        at: "AA2007",
        formula: "REGEXTEST(\"abc\",\"b\")",
        shape: Shape::Plain,
        result: Some(FormulaResult::Bool(true)),
    },
    Entry {
        at: "AA2008",
        formula: "CONCAT(\"a\",\"b\")",
        shape: Shape::Plain,
        result: Some(FormulaResult::String("ab")),
    },
    Entry {
        at: "AA2009",
        formula: "XLOOKUP(9,AA2000:AC2000,AA2000:AC2000)",
        shape: Shape::Plain,
        result: Some(FormulaResult::Error(ErrorValue::NotAvailable)),
    },
    Entry {
        at: "AA2010",
        formula: "AA2000:AC2000*2",
        shape: Shape::Array("AC2010"),
        result: Some(FormulaResult::Number(2.0)),
    },
    Entry {
        at: "AA2011",
        formula: "SUM(AA2000:AC2000)",
        shape: Shape::Plain,
        result: Some(FormulaResult::Number(6.0)),
    },
];
