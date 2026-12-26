//! Generated formulas of rules, for the properties of `prepare_rule` and of
//! the renames and deletes that rules follow. What a test expects of a
//! formula is what the parts it is built of say, not what the engine reads in
//! it.

use proptest::prelude::*;
use proptest::sample::select;

/// Sheet names as a formula writes them in front of `!`, each with the name
/// of the sheet. A name that cannot be written without quotes is quoted.
const PREFIXES: &[(&str, &str)] = &[
    ("Beta", "Beta"),
    ("bEtA", "bEtA"),
    ("'Beta'", "Beta"),
    ("Gamma", "Gamma"),
    ("Alpha", "Alpha"),
    ("'My Sheet'", "My Sheet"),
    ("E5x", "E5x"),
    ("'A1'", "A1"),
    ("'TRUE'", "TRUE"),
    ("日本", "日本"),
    ("'O''Brien'", "O'Brien"),
    ("'_xlfn.X'", "_xlfn.X"),
];

/// What an atom of a formula is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// One cell, which a `:` and a second cell make a range of.
    Cell,
    /// A range of cells, columns or rows: one reference.
    Range,
    /// A defined name or `#REF!`, which takes no sheet name of the rule.
    Name,
    /// A call of a function with the atom's argument.
    Call,
}

const ATOMS: &[(&str, Kind)] = &[
    ("A1", Kind::Cell),
    ("$B$2", Kind::Cell),
    ("C3", Kind::Cell),
    ("A1:B2", Kind::Range),
    ("A:C", Kind::Range),
    ("1:3", Kind::Range),
    ("Items", Kind::Name),
    ("rate", Kind::Name),
    ("#REF!", Kind::Name),
    ("SUM(", Kind::Call),
    ("MyFn(", Kind::Call),
    ("INDEX(", Kind::Call),
    ("_xlfn.X", Kind::Name),
];

/// What joins an atom to the one before it. `""` is used only before a quoted
/// sheet name: two unquoted atoms would be read as one word.
const JOINS: &[&str] = &[
    "+", "+", "+", ",", ",", ":", " : ", " :", ": ", "", " ", "&",
];

/// One atom of a generated formula with what is around it.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    join: &'static str,
    prefix: Option<(&'static str, &'static str)>,
    atom: (&'static str, Kind),
    /// The argument of a call.
    argument: (Option<(&'static str, &'static str)>, &'static str),
    closed: bool,
    parenthesized: bool,
    percent: bool,
}

fn prefix() -> impl Strategy<Value = Option<(&'static str, &'static str)>> {
    proptest::option::of(select(PREFIXES))
}

fn piece() -> impl Strategy<Value = Piece> {
    let argument = (prefix(), select(&["A1", "B2", "Items"][..]));
    (
        select(JOINS),
        prefix(),
        select(ATOMS),
        argument,
        proptest::bool::weighted(0.9),
        proptest::bool::weighted(0.1),
        proptest::bool::weighted(0.05),
    )
        .prop_map(
            |(join, prefix, atom, argument, closed, parenthesized, percent)| Piece {
                join,
                prefix,
                atom,
                argument,
                closed,
                parenthesized,
                percent,
            },
        )
}

/// A formula, in `SUM(…)` or not.
#[derive(Debug, Clone)]
pub(crate) struct Generated {
    pieces: Vec<Piece>,
    wrapped: bool,
}

pub(crate) fn generated() -> impl Strategy<Value = Generated> {
    (proptest::collection::vec(piece(), 1..4), any::<bool>())
        .prop_map(|(pieces, wrapped)| Generated { pieces, wrapped })
}

impl Generated {
    /// At how many places two values are written with no operator between
    /// them.
    pub(crate) fn touching(&self) -> usize {
        (self.pieces.iter().skip(1))
            .filter(|piece| piece.join.is_empty() && !piece.parenthesized && piece.quoted())
            .count()
    }

    /// Whether a sheet name is written in the formula.
    pub(crate) fn names_sheet(&self) -> bool {
        self.pieces.iter().any(|piece| {
            piece.prefix.is_some() || (piece.atom.1 == Kind::Call && piece.argument.0.is_some())
        })
    }

    /// Whether no `:` joins two atoms and no call has a sheet name in front,
    /// so that the delete of a sheet removes its own names and no other.
    pub(crate) fn deletes_one_name_at_a_time(&self) -> bool {
        let joined = (self.pieces.iter().skip(1)).any(|piece| piece.join.contains(':'));
        let named_call =
            (self.pieces.iter()).any(|piece| piece.atom.1 == Kind::Call && piece.prefix.is_some());
        !joined && !named_call
    }

    /// The formula as written, and the sheets it names in the order of the
    /// text, for a rule of the sheet `own`: each sheet name written, and
    /// `own` for each reference to cells that has none, the second cell of a
    /// range of two aside.
    pub(crate) fn render(&self, own: &str) -> (String, Vec<String>) {
        let mut text = String::new();
        let mut sheets = Vec::new();
        // Whether the atom before is one cell that a range can go on from.
        let mut open_cell = false;
        for (at, piece) in self.pieces.iter().enumerate() {
            let quoted = piece.quoted();
            let join = match piece.join {
                _ if at == 0 => "",
                "" if !quoted || piece.parenthesized => "+",
                "," if !self.wrapped => "+",
                join => join,
            };
            text.push_str(join);
            let second = open_cell
                && join == ":"
                && piece.atom.1 == Kind::Cell
                && piece.prefix.is_none()
                && !piece.parenthesized;
            open_cell = piece.ends_in_a_cell() && !second;
            piece.render(own, second, &mut text, &mut sheets);
        }
        if self.wrapped {
            text = format!("SUM({text})");
        }
        (text, sheets)
    }
}

impl Piece {
    /// Whether the piece starts with a quoted sheet name.
    fn quoted(&self) -> bool {
        self.prefix
            .is_some_and(|(written, _)| written.starts_with('\''))
    }

    /// Whether the text of the piece ends in one cell: a cell, or a cell that
    /// is the argument of a call that is not closed.
    fn ends_in_a_cell(&self) -> bool {
        let cell = match self.atom.1 {
            Kind::Cell => true,
            Kind::Call => !self.closed && self.argument.1 != "Items",
            Kind::Range | Kind::Name => false,
        };
        cell && !self.parenthesized && !self.percent
    }

    fn render(&self, own: &str, second: bool, text: &mut String, sheets: &mut Vec<String>) {
        let (atom, kind) = self.atom;
        if self.parenthesized {
            text.push('(');
        }
        match self.prefix {
            Some((written, sheet)) => {
                text.push_str(written);
                text.push('!');
                sheets.push(sheet.to_owned());
            }
            None if matches!(kind, Kind::Cell | Kind::Range) && !second => {
                sheets.push(own.to_owned());
            }
            None => {}
        }
        text.push_str(atom);
        if kind == Kind::Call {
            let (prefix, argument) = self.argument;
            match prefix {
                Some((written, sheet)) => {
                    text.push_str(written);
                    text.push('!');
                    sheets.push(sheet.to_owned());
                }
                None if argument != "Items" => sheets.push(own.to_owned()),
                None => {}
            }
            text.push_str(argument);
            if self.closed {
                text.push(')');
            }
        }
        if self.parenthesized {
            text.push(')');
        }
        if self.percent {
            text.push('%');
        }
    }
}
